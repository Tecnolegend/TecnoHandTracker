import sys,time,pickle,os;sys.path[:0]=['ds'];sys.path.append('tfl/lib/python3.13/site-packages')
from net import *;import cv2
from concurrent.futures import ThreadPoolExecutor
cv2.setNumThreads(1)
size,minutes,start,out,own=int(sys.argv[1]),float(sys.argv[2]),sys.argv[3],sys.argv[4],int(sys.argv[5]);LR=float(sys.argv[6]) if len(sys.argv)>6 else 5e-4
X,Y,N,Q,O,OY=pickle.load(open('ds/all.pkl','rb'));hold=np.arange(len(X))%20==0
rng=np.random.default_rng(1);F_=224/size
def motion(x,r):
    n=int(r.integers(3,9));k=np.zeros((n,n),np.float32);a=r.uniform(0,np.pi);c=(n-1)/2;cv2.line(k,(int(c-c*np.cos(a)),int(c-c*np.sin(a))),(int(c+c*np.cos(a)),int(c+c*np.sin(a))),1);return cv2.filter2D(x,-1,k/k.sum())
def poor(x,r,l):
    """A hand in poor light (l: share of good light), as a phone shows it: brightened again, with its grain."""
    w=x**2.2*l;n=x.shape[0]
    if r.random()<.6: w=w*(1+np.array([1,.1,-1],'f4')*r.uniform(-.15,.55)).astype('f4')  # a warm lamp
    if r.random()<.4:  # light from one side
        a=r.uniform(0,6.283);g=np.linspace(-1,1,n,dtype='f4');g=(np.cos(a)*g[None]+np.sin(a)*g[:,None])*r.uniform(.4,.95);w=w*np.clip(1+g,.05,2)[...,None]
    d=r.normal(0,1,w.shape).astype('f4')*np.sqrt(np.maximum(w,0)/900+.004**2)
    b=r.uniform(.3,1.4);d=cv2.GaussianBlur(d,(0,0),b)*(1+b*.8)  # phones smear grain into spots
    w=np.clip((w+d)*min(r.uniform(.5,1)/l,r.uniform(5,16)),0,1)**(1/2.2)
    if r.random()<.5: w=cv2.GaussianBlur(w.astype('f4'),(0,0),r.uniform(.4,1.3))  # and wipe details away
    return w.astype('f4')
def hard(x,r):
    """What the benchmark is hard with: a window behind the hand, something in front of it, the edge of the picture."""
    n=x.shape[0];v=r.random();yy,xx=np.mgrid[:n,:n].astype('f4')/n-.5
    if v<.4:  # dark in the middle, glaring around it
        d=np.clip((np.sqrt((xx-r.normal(0,.05))**2+(yy-r.normal(0,.05))**2)-r.uniform(.2,.4))/r.uniform(.05,.3),0,1)[...,None]
        x=x**r.uniform(1,1.3)*r.uniform(.25,.7)*(1-d)+np.clip(x*r.uniform(1,1.8)+r.uniform(0,.6),0,1)*d
    elif v<.7:  # a bar, a pen, another finger
        a=r.uniform(0,np.pi);o=r.uniform(-.35,.35);d=np.abs(xx*np.cos(a)+yy*np.sin(a)-o);x=np.where((d<r.uniform(.02,.09))[...,None],r.uniform(0,.9,3).astype('f4')*r.uniform(.3,1),x)
    else:  # cut off, as the analyzer fills it
        c=int(n*r.uniform(.05,.3));k=r.integers(0,4);x=np.rot90(x,k).copy();x[:c]=0;x=np.rot90(x,-k).copy()
    return x.astype('f4')
def make(b,y,seed,aug=True,light=None):
    r=np.random.default_rng(seed);im=cv2.imdecode(np.frombuffer(b,np.uint8),1)[...,::-1]
    rot,sc,sh,fl=(r.normal(0,.16),r.uniform(.85,1.2),r.normal(0,.03,2),r.random()<.5) if aug else (r.normal(0,.05),r.uniform(.95,1.05),r.normal(0,.01,2),False)
    if aug and r.random()<.35:  # a hand far from the camera has few pixels
        k=int(r.uniform(70,200));im=cv2.resize(cv2.resize(im,(k,k),interpolation=cv2.INTER_AREA),(288,288),interpolation=cv2.INTER_LINEAR)
    k=192*sc/size;co,si=np.cos(rot)*k,np.sin(rot)*k;A=np.array([[co,-si],[si,co]]);c=np.array([144,144])+sh*192;M=np.c_[A,c-A@[size/2,size/2]]
    x=cv2.warpAffine(im,M,(size,size),flags=cv2.INTER_LINEAR|cv2.WARP_INVERSE_MAP).astype(np.float32)/255
    if aug:
        if r.random()<.25: x=motion(x,r)
        if r.random()<.1: x=motion(motion(x,r),r)  # very fast
        if r.random()<.25: x=hard(x,r)
        if r.random()<.5: x=np.clip(x*r.uniform(.75,1.25,3).astype('f4'),0,1)
        if r.random()<.5: x=np.clip((x-.5)*r.uniform(.6,1.3)+.5+r.uniform(-.12,.12),0,1).astype('f4')
        if r.random()<.6:
            l=float(np.exp(r.uniform(np.log(.008),np.log(.6))))
            if r.random()<.35: x=motion(x,r)  # long exposure
            x=poor(x,r,l)
    elif light: x=poor(x,r,light)
    if fl: x=x[:,::-1]
    if y is None: return x.transpose(2,0,1).copy(),None
    p=(y[:42].reshape(21,2)-M[:,2])@np.linalg.inv(A).T*F_;z=y[42:63]*288/(k*size)*224/288;w=y[63:126].reshape(21,3).copy()
    z=y[42:63]/(k*size)*224
    c,s=np.cos(rot),np.sin(rot);w[:,:2]=w[:,:2]@np.array([[c,-s],[s,c]])
    if fl: p=p.copy();p[:,0]=224-F_-p[:,0]+0;w[:,0]*=-1
    return x.transpose(2,0,1).copy(),np.r_[p.ravel(),z,w.ravel()].astype('f4')
T=torch.ones(21);T[[4,8,12,16]]=3;T[20]=1.5;T/=T.mean()
def gaps(p): return torch.stack([(p[:,4]-p[:,t]).square().sum(-1).add(1e-8).sqrt() for t in(8,12,16)],1)
def split(y): return y[:,:42].view(-1,21,2),y[:,42:63],y[:,63:126].view(-1,21,3)
def loss(r,y,q,n):
    s,f,w=r[1][:,0],r[2].view(-1,21,3),r[3].view(-1,21,3);P,Z,W=split(y);f,w=f[:n],w[:n]
    pl=torch.maximum((P[:,9]-P[:,0]).norm(dim=1),1.3*(P[:,5]-P[:,17]).norm(dim=1)).clamp(min=20);d=(f[...,:2]-P).abs().sum(-1)/pl[:,None]
    a=(torch.where(d<.02,d*d*25,d-.01)*T).mean();b=((f[...,2]-Z).abs()/pl[:,None]).mean()
    wl=(W[:,9]-W[:,0]).norm(dim=1).clamp(min=.05);c=((w-W).abs().sum(-1)/wl[:,None]*T).mean()
    g=((gaps(f[...,:2])-gaps(P)).abs()/pl[:,None]).mean();h=((gaps(w)-gaps(W)).abs()/wl[:,None]).mean()
    e=F.binary_cross_entropy_with_logits(s,q);return a+.3*b+.4*c+.7*g+.4*h+.15*e,(a,c,g,h,e)
@torch.no_grad()
def test(net,B,Yt,light=None):
    D=[make(b,y,i,False,light) for i,(b,y) in enumerate(zip(B,Yt))];x=torch.tensor(np.array([d[0] for d in D]));y=torch.tensor(np.array([d[1] for d in D]));R=[net(x[i:i+64]) for i in range(0,len(x),64)]
    s,f,w=torch.cat([r[1] for r in R])[:,0],torch.cat([r[2] for r in R]).view(-1,21,3),torch.cat([r[3] for r in R]).view(-1,21,3);P,Z,W=split(y);pl=(P[:,9]-P[:,0]).norm(dim=1);wl=(W[:,9]-W[:,0]).norm(dim=1)
    d=(f[...,:2]-P).norm(dim=-1)/pl[:,None]*100;g=((gaps(f[...,:2])-gaps(P)).abs()/pl[:,None]).median(0)[0];h=((gaps(w)-gaps(W)).abs()/wl[:,None]).median(0)[0]
    return 'tip %.1f p90 %.1f thumb %.1f | gaps flat %.3f %.3f %.3f space %.3f %.3f | sure<.5 %d of %d'%(d[:,8].median(),d[:,8].quantile(.9),d[:,4].median(),*g,h[0],h[1],(torch.sigmoid(s)<.5).sum(),len(s))
if __name__=='__main__':
    torch.set_num_threads(4);net=Lite(start).to(memory_format=torch.channels_last)
    for n,p in net.p.items(): p.requires_grad_(True)
    tr=np.flatnonzero(~hold);te=np.flatnonzero(hold)[:400];pos=[(X[i],Y[i]) for i in tr];cutoff=len(O)*7//10;ow=[(b,y) for b,y in zip(O[:cutoff],OY[:cutoff])];O=O[cutoff:];OY=OY[cutoff:]  # the rest only for tests
    tests=[(f'{n} light {l or 1}',b,y,l) for n,b,y in(('new hands',[X[i] for i in te],Y[te]),('video',O,OY)) for l in(None,.08,.025)]
    for nm,b,y,l in tests: print('before',nm,test(net,b,y,l),flush=True)
    dec=[p for p in net.p.values() if p.ndim>1];oth=[p for p in net.p.values() if p.ndim==1]
    op=torch.optim.AdamW([{'params':dec,'weight_decay':1e-4},{'params':oth,'weight_decay':0}],lr=LR);ema={k:v.detach().clone() for k,v in net.p.items()}
    B,NB=48,8;end=minutes*60;STATE=out+'.state';T0=time.time()
    if os.path.exists(STATE):
        z=torch.load(STATE,weights_only=False);op.load_state_dict(z['op']);T0-=z['spent'];step0=z['step']
        with torch.no_grad():
            for k,v in net.p.items(): v.copy_(z['p'][k])
        ema=z['ema'];print('goes on at minute',round(z['spent']/60),flush=True)
    else: step0=0
    ex=ThreadPoolExecutor(2);step=step0;av=np.zeros(6);last=time.time()
    tough=np.full(len(N)-600,.3);nq=len(tough)
    def batch(s):
        r=np.random.default_rng(1000+s);n=B-NB;it=[pos[i] for i in r.integers(0,len(pos),n)]
        if own:
            for k in range(n//5): it[k]=ow[r.integers(0,len(ow))]
        ne=r.choice(nq,NB,p=(tough+.02)/(tough+.02).sum());D=[make(b,y,s*100+j) for j,(b,y) in enumerate(it)]+[make(N[i],None,s*100+60+j) for j,i in enumerate(ne)]
        return torch.tensor(np.array([d[0] for d in D])),torch.tensor(np.array([d[1] for d in D[:n]])),torch.tensor(np.r_[np.array([y[126] for _,y in it]),Q[ne]].astype('f4')),n,ne
    fut=[ex.submit(batch,step+s) for s in range(3)];nx=step+3
    def snap(path):
        keep={k:v.detach().clone() for k,v in net.p.items()}
        with torch.no_grad():
            for k,v in net.p.items(): v.copy_(ema[k])
            net.save(path)
            for k,v in net.p.items(): v.copy_(keep[k])
    while time.time()-T0<end:
        x,y,q,n,ne=fut.pop(0).result();fut.append(ex.submit(batch,nx));nx+=1;f=(time.time()-T0)/end;lr=LR*min(1,(step+1)/100)*(.5*(1+np.cos(np.pi*f))+.01)
        for g in op.param_groups: g['lr']=lr
        out_=net(x.to(memory_format=torch.channels_last));l,parts=loss(out_,y,q,n);tough[ne]=.5*tough[ne]+.5*np.abs(torch.sigmoid(out_[1][n:,0].detach()).numpy()-Q[ne]);op.zero_grad();l.backward();torch.nn.utils.clip_grad_norm_(net.p.values(),2.);op.step();step+=1;m=min(.998,step/(step+20))
        with torch.no_grad():
            for k,v in net.p.items(): ema[k].lerp_(v,1-m)
        av=av*.98+.02*np.array([l.item(),*[p.item() for p in parts]])
        if time.time()-last>300: last=time.time();print(round((last-T0)/60),'min step',step,(av/(1-.98**(step-step0))).round(4),flush=True);snap(out);torch.save(dict(op=op.state_dict(),p={k:v.detach() for k,v in net.p.items()},ema=ema,step=step,spent=time.time()-T0),STATE+'.new');os.replace(STATE+'.new',STATE)
    with torch.no_grad():
        for k,v in net.p.items(): v.copy_(ema[k])
    net.save(out)
    for nm,b,y,l in tests: print('after',nm,test(net,b,y,l),flush=True)
    r=[]
    with torch.no_grad():
        D=np.array([make(b,None,i,False)[0] for i,b in enumerate(N[-600:])]);s=torch.sigmoid(torch.cat([net(torch.tensor(D[i:i+64]))[1] for i in range(0,len(D),64)]))[:,0].numpy();print('no hand, sure>.7: ours',(s>.7).sum(),'teacher',(Q[-600:]>.7).sum())
