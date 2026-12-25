import os,torch,json,numpy as np,torch.nn as nn,torch.nn.functional as F
class Lite(nn.Module):
    """The small hand network. Works for every picture size, because it averages at the end."""
    def __init__(s,path=os.environ.get('BASE','ds/big.npz')):
        super().__init__();z=np.load(path);s.ops=json.loads(str(z['ops']));s.p=nn.ParameterDict()
        for k,_,_,w,b,*_ in s.ops:
            if k in('c','dw','fc'):
                a=torch.tensor(z[f'w{w}'])
                if k=='c': a=a.permute(0,3,1,2)
                if k=='dw': a=a.permute(3,0,1,2)
                s.p[f'w{w}']=nn.Parameter(a.contiguous());s.p[f'w{b}']=nn.Parameter(torch.tensor(z[f'w{b}']))
    def forward(s,x):
        v={0:x};R=[]
        for k,a,y,w,b,st,act in s.ops:
            if k in('c','dw'):
                W=s.p[f'w{w}'];n=W.shape[2];h=v[a]
                t=max((-(-h.shape[2]//st)-1)*st+n-h.shape[2],0)
                if t%2: h=F.pad(h,(t//2,t-t//2)*2);pad=0
                else: pad=t//2
                h=F.conv2d(h,W,s.p[f'w{b}'],st,pad,groups=W.shape[0] if k=='dw' else 1);v[y]=F.hardtanh(h,0,6,inplace=True) if act==3 else h
            elif k=='add': v[y]=v[a]+v[w]
            elif k=='pool': v[y]=F.max_pool2d(v[a],2)
            elif k=='mean': v[y]=v[a].mean((2,3))
            else: R.append(F.linear(v[a],s.p[f'w{w}'],s.p[f'w{b}']))
        return R
    def save(s,path):
        z=dict(np.load(os.environ.get('BASE','ds/big.npz')))
        for k,_,_,w,b,*_ in s.ops:
            if k in('c','dw','fc'):
                a=s.p[f'w{w}'].detach().clone()
                if k=='c': a=a.permute(0,2,3,1)
                if k=='dw': a=a.permute(1,2,3,0)
                z[f'w{w}']=a.contiguous().numpy();z[f'w{b}']=s.p[f'w{b}'].detach().numpy()
        np.savez(path,**z)
