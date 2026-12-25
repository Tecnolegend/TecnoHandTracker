import sys,re,json;sys.path[:0]=['own']
from lib import *
def build(npz,size,out):
    m=t.ModelT.InitFromObj(t.Model.GetRootAsModel(open('own/full.tflite' if size==224 else 'own/lite.tflite','rb').read(),0));g=m.subgraphs[0];z=dict(np.load(npz)) if npz else {}
    if npz and size==160: z['w199'],z['w170']=z['w221'],z['w256']  # train.py teaches 'is it a hand' in the first yes/no output, the analyzer reads the second
    for k in z:
        if k[0]=='w':
            i=int(k[1:]);b=m.buffers[g.tensors[i].buffer];assert len(b.data)==z[k].size*4,k;b.data=np.frombuffer(np.ascontiguousarray(z[k]).astype('<f4').tobytes(),np.uint8)
    f=size/224
    for x in g.tensors:
        s=list(x.shape)
        if len(s)==4 and s[0]==1 and s[1]==s[2] and s[1] in(224,112,56,28,14,7) and not len(m.buffers[x.buffer].data if m.buffers[x.buffer].data is not None else []): x.shape=np.array([1,round(s[1]*f),round(s[2]*f),s[3]],np.int32)
        x.shapeSignature=None
    fb=flatbuffers.Builder(1<<24);fb.Finish(m.Pack(fb),b'TFL3');open(out,'wb').write(bytes(fb.Output()))
def quant(src,crops,out):
    from ai_edge_quantizer import quantizer,recipe
    q=quantizer.Quantizer(src,recipe.static_wi8_ai8()+[dict(regex='.*',operation=o,algorithm_key='no_quantize',op_config={}) for o in('FULLY_CONNECTED','LOGISTIC','INPUT','OUTPUT')]);c=q.calibrate({'serving_default':[{'image':x[None].astype(np.float32)/255} for x in crops]});q.quantize(c).export_model(out,overwrite=True)
if __name__=='__main__':
    npz,size,out=sys.argv[1],int(sys.argv[2]),sys.argv[3];X=np.load('pf/X.npy')[::int(sys.argv[4]) if len(sys.argv)>4 else 5];X=np.array([cv2.resize(x,(size,size),interpolation=cv2.INTER_AREA) for x in X])
    build(None if npz=='-' else npz,size,out+'.f.tflite');quant(out+'.f.tflite',X,out)
