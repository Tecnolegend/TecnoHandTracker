import torch,numpy as np,torch.nn as nn,torch.nn.functional as F
from ai_edge_litert import schema_py_generated as t
B=t.BuiltinOperator
def load(path):
    m=t.ModelT.InitFromObj(t.Model.GetRootAsModel(open(path,'rb').read(),0));return m,m.subgraphs[0]
def data(m,g,i):
    x=g.tensors[i];b=bytes(bytearray(m.buffers[x.buffer].data));return np.frombuffer(b,{0:'<f4',1:'<f2',2:'<i4'}[x.type]).reshape(x.shape)
class Finder(nn.Module):
    """The network that looks for palms, read from its tflite file. Input: 0 to 1, n x 3 x 192 x 192."""
    def __init__(s,path):
        super().__init__();m,g=load(path);s.p=nn.ParameterDict();s.o=[];s.src={};s.io=(int(g.inputs[0]),[int(i) for i in g.outputs])
        for o in g.operators:
            c=m.operatorCodes[o.opcodeIndex].builtinCode;i=[int(x) for x in o.inputs];y=int(o.outputs[0]);b=o.builtinOptions
            if c==B.DEQUANTIZE: s.src[y]=i[0];continue
            def w(k,perm=None):
                a=data(m,g,s.src.get(k,k)).astype('f4');a=torch.tensor(a.transpose(perm) if perm else a).contiguous()
                if f'w{k}' not in s.p: s.p[f'w{k}']=nn.Parameter(a)
            if c==B.CONV_2D: w(i[1],(0,3,1,2));w(i[2]);s.o.append(('c',i,y,b.strideW,b.padding))
            elif c==B.DEPTHWISE_CONV_2D: w(i[1],(3,0,1,2));w(i[2]);s.o.append(('dw',i,y,b.strideW,b.padding))
            elif c==B.PRELU: w(i[1]);s.o.append(('prelu',i,y,0,0))
            elif c==B.ADD: s.o.append(('add',i,y,0,0))
            elif c==B.MAX_POOL_2D: s.o.append(('pool',i,y,0,0))
            elif c==B.PAD: s.o.append(('pad',i,y,int(data(m,g,i[1])[3][1]),0))
            elif c==B.RESIZE_BILINEAR: s.o.append(('up',i,y,0,0))
            elif c==B.RESHAPE: s.o.append(('flat',i,y,int(data(m,g,i[1])[-1]),0))
            elif c==B.CONCATENATION: s.o.append(('cat',i,y,0,0))
            else: raise Exception(c)
    def forward(s,x):
        v={s.io[0]:x}
        for k,i,y,st,pad in s.o:
            a=v[i[0]]
            if k in('c','dw'):
                W=s.p[f'w{i[1]}'];n=W.shape[2];q=0
                if pad==0:
                    q=max((-(-a.shape[2]//st)-1)*st+n-a.shape[2],0)
                    if q%2: a=F.pad(a,(q//2,q-q//2)*2);q=0
                v[y]=F.conv2d(a,W,s.p[f'w{i[2]}'],st,q//2,groups=W.shape[0] if k=='dw' else 1)
            elif k=='prelu': v[y]=F.prelu(a,s.p[f'w{i[1]}'].view(-1))
            elif k=='add': v[y]=a+v[i[1]]
            elif k=='pool': v[y]=F.max_pool2d(a,2)
            elif k=='pad': v[y]=F.pad(a,(0,0,0,0,0,st))
            elif k=='up': v[y]=F.interpolate(a,scale_factor=2,mode='bilinear',align_corners=False)
            elif k=='flat': v[y]=a.permute(0,2,3,1).reshape(len(a),-1,st)
            elif k=='cat': v[y]=torch.cat([v[j] for j in i],1)
        return v[s.io[1][0]],v[s.io[1][1]][...,0]
    def save(s,src,dst,keep=lambda k:True):
        """Puts the weights back at the same places of the file, so everything else stays byte for byte."""
        m,g=load(src);raw=bytearray(open(src,'rb').read());q=t.Model.GetRootAsModel(bytes(raw),0)
        for k,p in s.p.items():
            i=int(k[1:]);j=s.src.get(i,i);old=bytes(bytearray(m.buffers[g.tensors[j].buffer].data));a=p.detach().numpy();sh=g.tensors[j].shape
            if a.ndim==4: a=a.transpose(1,2,3,0) if tuple(a.transpose(1,2,3,0).shape)==tuple(sh) and any(o[0]=='dw' and o[1][1]==i for o in s.o) else a.transpose(0,2,3,1)
            new=np.ascontiguousarray(a.reshape(sh)).astype({0:'<f4',1:'<f2'}[g.tensors[j].type]).tobytes();assert len(new)==len(old)
            v=q.Buffers(g.tensors[j].buffer);at=v._tab.Vector(v._tab.Offset(4));assert raw[at:at+len(old)]==old;raw[at:at+len(old)]=new
        open(dst,'wb').write(raw)
