# How sure is a model on pictures without a hand? neg.py model...
import sys;ms=sys.argv[1:];sys.argv=['x','160','0','-','x','0'];exec(open('ds/train.py').read().split("if __name__")[0])
from ai_edge_litert.interpreter import Interpreter
print('negatives',len(N),'positives',len(X),'teacher Q quantiles',np.quantile(Q,[.1,.5,.9,.99]).round(3),'Q>.5',(Q>.5).mean().round(3))
def syn(i,n):
    r=np.random.default_rng(i);v=i%5;im=np.ones((n,n,3),'f4')*r.uniform(0,1,3).astype('f4')
    if v==1: im=np.clip(im+cv2.GaussianBlur(r.normal(0,1,(n,n,3)).astype('f4'),(0,0),r.uniform(5,30))*r.uniform(1,8),0,1)
    if v==2: im=np.clip(im*.2+r.normal(0,.05,(n,n,3)).astype('f4'),0,1)
    if v==3:
        for _ in range(3): cv2.ellipse(im,(int(r.integers(0,n)),int(r.integers(0,n))),(int(r.integers(15,70)),int(r.integers(15,70))),float(r.uniform(0,180)),0,360,(.75*r.uniform(.6,1.2),.55,.45),-1)
        im=cv2.GaussianBlur(im,(0,0),2)
    if v==4:
        for _ in range(12): a=r.integers(0,n,4);cv2.rectangle(im,(int(a[0]),int(a[1])),(int(a[2]),int(a[3])),tuple(float(c) for c in r.uniform(0,1,3)),-1)
    return im.astype('f4')
te=np.arange(len(N)-300,len(N));pos=np.flatnonzero(hold)[:200]
for m in ms:
    it=Interpreter(m,num_threads=1);it.allocate_tensors();a=it.get_input_details()[0];o=it.get_output_details();n=int(a['shape'][1])
    def run(x): it.set_tensor(a['index'],np.ascontiguousarray(x)[None].astype('f4'));it.invoke();return [float(it.get_tensor(k['index']).ravel()[0]) for k in o if np.prod(k['shape'])==1]
    if m==ms[0]: print([(k['name'],k['shape'].tolist()) for k in o])
    globals()['size']=n;globals()['F_']=224/n
    P=lambda L:np.array([run(x) for x in L])
    for nm,L in (('photo',[make(N[i],None,int(i),False)[0].transpose(1,2,0) for i in te]),('photo dark',[make(N[i],None,int(i),False,.05)[0].transpose(1,2,0) for i in te]),('hands',[make(X[i],Y[i],int(i),False)[0].transpose(1,2,0) for i in pos])):
        s=P(L);print(m.split('/')[-1],nm,'share >.5 per one-number output',(s>.5).mean(0).round(3),flush=True)
    s=P([syn(i,n) for i in range(250)]);print(m.split('/')[-1],'made up',{k:(s[v::5]>.5).mean(0).round(2).tolist() for v,k in enumerate(('flat','blobs','grain','ellipses','boxes'))},flush=True)
