# Teaches the finder to answer in poor light as the original does in good light: train.py minutes out.tflite [lr]
import sys,time,pickle,os;sys.path[:0]=['fd','ds'];sys.path.append('tfl/lib/python3.13/site-packages')
import cv2;cv2.setNumThreads(1)
from net import *
from concurrent.futures import ThreadPoolExecutor
exec(open('ds/train4.py').read().split('def motion')[1].join(['def motion','']).split('def hard')[0])
SRC='own/palm.tflite';VAL=600
def frame(b,r,aug=True):
    """A square cut of the picture, 384 px, 0 to 1."""
    im=cv2.imdecode(np.frombuffer(b,np.uint8),1)[...,::-1];h,w=im.shape[:2];S=max(h,w)
    rot,sc=(r.normal(0,.25),np.exp(r.uniform(-.75,.35))) if aug else (0,1);k=S*sc/384;co,si=np.cos(rot)*k,np.sin(rot)*k;A=np.array([[co,-si],[si,co]])
    if aug and r.random()<.5: A[:,0]*=-1
    lim=max(0,(1-sc)/2)*S*.9;c=np.array([w/2,h/2])+(r.uniform(-1,1,2)*np.minimum(lim,[w/2,h/2]) if aug else 0)
    return cv2.warpAffine(im,np.c_[A,c-A@np.array([192,192])],(384,384),flags=cv2.INTER_LINEAR|cv2.WARP_INVERSE_MAP,borderMode=cv2.BORDER_CONSTANT if r.random()<.6 else cv2.BORDER_REPLICATE).astype('f4')/255
def window(x,r,at=None):
    """Bright behind, dark in front: an uneven blob in the shade, as a camera that sees a window shows it."""
    n=x.shape[0];yy,xx=np.mgrid[:n,:n].astype('f4')/n;w=x**2.2
    cx,cy=(at if at is not None and r.random()<.7 else r.uniform(.2,.8,2));t=r.uniform(0,3.14);a,b=r.uniform(.12,.4,2);u=(xx-cx)*np.cos(t)+(yy-cy)*np.sin(t);v=-(xx-cx)*np.sin(t)+(yy-cy)*np.cos(t)
    d=np.clip((np.hypot(u/a,v/b)-1)/r.uniform(.05,.8),0,1)[...,None]
    if r.random()<.3: d=np.clip((w.mean(-1,keepdims=True)-r.uniform(.05,.3))/r.uniform(.05,.3),0,1).astype('f4')  # only what is bright glares
    return (np.clip(w*r.uniform(.02,.25)*(1-d)+np.clip(w*r.uniform(1,2.5)+r.uniform(0,.8),0,1)*d,0,1)**(1/2.2)).astype('f4')
def see(x,r=None):
    x=cv2.resize(x,(192,192),interpolation=cv2.INTER_AREA)
    if r is not None and r.random()<.35: x=cv2.GaussianBlur(x,(0,0),r.uniform(.3,.9))
    return x
def pair(b,seed,kind=None):
    r=np.random.default_rng(seed);x=frame(b,r,kind is None);c=see(x);q=r.random() if kind is None else kind
    if q<.3: y=np.clip(x*r.uniform(.6,1.3)+r.uniform(-.08,.08),0,1).astype('f4') if kind is None else x
    elif q<.68: y=poor(x,r,np.exp(r.uniform(np.log(.02),np.log(.25))) if kind is None else .03)
    else: y=window(x,r)
    y=see(y,r)
    if q>=.3 and r.random()<.4: y=np.sqrt(y)  # the analyzer's look with bright shadows
    return c.transpose(2,0,1).copy(),y.transpose(2,0,1).copy()
CT=np.array([((x+.5)/n,(y+.5)/n) for n,k in((24,2),(12,6)) for y in range(n) for x in range(n) for _ in range(k)],'f4')
def best(o): 
    s=torch.sigmoid(o[1]);i=s.argmax(1);k=torch.arange(len(i));b=o[0][k,i];return s[k,i].numpy(),(b[:,:2]/192+torch.tensor(CT)[i]).numpy(),(b[:,2]/192).numpy()
@torch.no_grad()
def test(n,te,P,cold):
    out=[]
    for name,(C,Y) in P.items():
        a=[best([torch.cat(z) for z in zip(*[m(x[i:i+64]) for i in range(0,len(x),64)])]) for m,x in((te,C),(n,Y))];t,s=a;ok=t[0]>.5;hit=ok&(s[0]>.5)&(np.hypot(*(t[1]-s[1]).T)<.5*t[2])
        out.append('%s %.1f %% found, %.1f %% elsewhere'%(name,100*hit[ok].mean(),100*((s[0]>.5)&~hit).mean()))
    s=np.concatenate([best(n(cold[i:i+64]))[0] for i in range(0,len(cold),64)]);out.append('faces %.1f %%'%(100*(s>.5).mean()));return ' | '.join(out)
if __name__=='__main__':
    minutes,dst=float(sys.argv[1]),sys.argv[2];LR=float(sys.argv[3]) if len(sys.argv)>3 else 3e-4;torch.set_num_threads(4)
    X=sum([pickle.load(open(f'fd/{i}.pkl','rb')) for i in(0,1) if os.path.exists(f'fd/{i}.pkl')],[]);np.random.default_rng(0).shuffle(X);V,X=X[:VAL],X[VAL:];print(len(X),'pictures',flush=True)
    te,n=Finder(SRC),Finder(os.environ.get('START',SRC));te.eval();n.to(memory_format=torch.channels_last);te.to(memory_format=torch.channels_last)
    P={}
    for nm,k in(('good light',0),('dark',.5),('window',.9)): D=[pair(b,i,k) for i,b in enumerate(V)];P[nm]=[torch.tensor(np.array(z)) for z in zip(*D)]
    c=np.fromfile('neg/cold.rgba',np.uint8).reshape(-1,640,480,4)[...,:3];cold=torch.tensor(np.array([see(np.pad(x,((0,0),(80,80),(0,0))).astype('f4')/255).transpose(2,0,1) for x in c]))
    print('before',test(n,te,P,cold),flush=True);raw_=open(SRC,'rb').read();m_,g_=load(SRC)
    for k,p in n.p.items():
        if raw_.count(bytes(bytearray(m_.buffers[g_.tensors[n.src.get(int(k[1:]),int(k[1:]))].buffer].data)))!=1: p.requires_grad_(False);print('stays',k,p.shape,float(p.abs().max()))  # shared empty weights
    home={k:v.detach().clone() for k,v in n.p.items()};ema={k:v.clone() for k,v in home.items()}
    op=torch.optim.AdamW([p for p in n.p.values() if p.requires_grad],LR,weight_decay=0);ex=ThreadPoolExecutor(3);B=32;T0=last=time.time();end=minutes*60;step=0
    def batch(s): r=np.random.default_rng(9000+s);D=[pair(X[i],s*100+j) for j,i in enumerate(r.integers(0,len(X),B))];return [torch.tensor(np.array(z)) for z in zip(*D)]
    fut=[ex.submit(batch,s) for s in range(4)];nx=4;av=0
    while time.time()-T0<end:
        C,Y=fut.pop(0).result();fut.append(ex.submit(batch,nx));nx+=1;f=(time.time()-T0)/end
        for g in op.param_groups: g['lr']=LR*min(1,(step+1)/200)*(.5*(1+np.cos(np.pi*f))+.01)
        with torch.no_grad(): tb,ts=te(C.to(memory_format=torch.channels_last));tp=torch.sigmoid(ts)
        b,s=n(Y.to(memory_format=torch.channels_last));p=torch.sigmoid(s.detach());w=(1+1.5*tp)*(.1+(p-tp).abs())*torch.where((p>tp)&(tp<.2),2.5,1.)
        l=(F.binary_cross_entropy_with_logits(s.clamp(-20,20),tp,reduction='none')*w).sum()/B*.3;m=tp>.3
        if m.any(): sz=tb[m][:,2:3].clamp(min=8);l=l+4*(F.smooth_l1_loss(b[m]/sz,tb[m]/sz,reduction='none',beta=.05).mean(1)*tp[m]).sum()/m.sum()
        l=l+2*sum((q-home[k]).square().sum() for k,q in n.p.items());op.zero_grad();l.backward();torch.nn.utils.clip_grad_norm_([p for p in n.p.values() if p.requires_grad],3.);op.step();step+=1;av=.98*av+.02*l.item()
        with torch.no_grad():
            for k,q in n.p.items(): ema[k].lerp_(q,1-min(.998,step/(step+20)))
        if time.time()-last>(60 if minutes<3 else 600) or time.time()-T0>=end:
            last=time.time();keep={k:q.detach().clone() for k,q in n.p.items()}
            with torch.no_grad():
                for k,q in n.p.items(): q.copy_(ema[k])
            print(round((last-T0)/60),'min step',step,round(av/(1-.98**step),4),test(n,te,P,cold),flush=True);n.save(SRC,dst)
            with torch.no_grad():
                for k,q in n.p.items(): q.copy_(keep[k])
