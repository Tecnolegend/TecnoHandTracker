import numpy as np,sys,torch,time
from torch import nn
torch.set_num_threads(2);torch.manual_seed(1);np.random.seed(1)
d=np.load(sys.argv[1]);X,L,S,names=d['X'],d['L'],d['S'],list(d['names']);a=np.load(sys.argv[2])
cls={'palm':1,'stop':1,'stop_inverted':1,'peace':2,'peace_inverted':2,'fist':3,'like':4,'four':1,'two_up':2,'two_up_inverted':2,'three2':2,
     'dislike':5,'call':6,'rock':7,'three':8}
C=9
skip=()
m=np.array([-1 if n in skip else cls.get(n,0) for n in names]);Y=m[L]
P=X.copy();P[...,0]*=a[:,None]
def norm(P):
    D=lambda i,j:(P[:,i]-P[:,j]).norm(dim=1)
    s=torch.maximum(D(0,9),1.3*D(5,17)).clamp_min(1e-6)
    return ((P-(P[:,0:1]+P[:,9:10])/2)/s[:,None,None])
def aug(p):
    n=len(p);p=p.clone()
    p[...,0]*=torch.exp(torch.randn(n,1)*.07)*(torch.randint(0,2,(n,1))*2-1)
    t=torch.randn(n)*.2;c,s=t.cos(),t.sin()
    p=torch.stack([p[...,0]*c[:,None]-p[...,1]*s[:,None],p[...,0]*s[:,None]+p[...,1]*c[:,None]],-1)
    return norm(p+torch.randn_like(p)*torch.rand(n,1,1)*.07)
def turn(p,by):
    c,s=by.cos()[:,None],by.sin()[:,None]
    return torch.stack([p[...,0]*c-p[...,1]*s,p[...,0]*s+p[...,1]*c],-1)
T=torch.from_numpy(P);Yt=torch.from_numpy(Y)
# The app's own clicking and scrolling grips are not in the data and must not look like a pose.
G=torch.from_numpy(np.loadtxt(sys.argv[5],dtype=np.float32).reshape(-1,21,2))
tr=np.where((S==0)&(Y>=0))[0]; N=norm(T)
# Optional: the points of one's own hand (P), the shape (Y) and the photo they are from (K).
O_=np.load(sys.argv[7]) if len(sys.argv)>7 else None
if O_ is not None:
    keep=~np.isin(O_['K'],[int(v) for v in sys.argv[8].split(',')]) if len(sys.argv)>8 else slice(None)
    OP=norm(torch.from_numpy(O_['P'][keep]));OY=torch.from_numpy(O_['Y'][keep]);OW=1/torch.bincount(OY,minlength=C).float()[OY]
H=tuple(int(v) for v in sys.argv[6].split(','));L_=[];n=42
for h in H: L_+=[nn.Linear(n,h),nn.ReLU()];n=h
net=nn.Sequential(*L_,nn.Linear(n,C))
print('weights',sum(p.numel() for p in net.parameters()))
E=int(sys.argv[4]);B=2048;steps=E*(len(tr)//B);opt=torch.optim.AdamW(net.parameters(),3e-3,weight_decay=1e-4)
sch=torch.optim.lr_scheduler.OneCycleLR(opt,6e-3,total_steps=steps);lf=nn.CrossEntropyLoss(label_smoothing=.02)
t0=time.time()
for e in range(E):
    o=torch.from_numpy(np.random.permutation(tr))
    for i in range(len(tr)//B):
        b=o[i*B:(i+1)*B];g=G[torch.randint(0,len(G),(200,))]
        g=g+torch.randn_like(g)*.05
        near=N[b];like=(Yt[b]==4)|(Yt[b]==5)
        # People hold a thumb up with the hand at any slant.
        near[like]=turn(near[like],torch.randn(int(like.sum()))*.35)
        x=[aug(near),aug(norm(g))];y=[Yt[b],torch.zeros(200,dtype=torch.long)]
        if O_ is not None: k=torch.multinomial(OW,160);x.append(aug(OP[k]));y.append(OY[k])
        x=torch.cat(x);y=torch.cat(y)
        loss=lf(net(x.flatten(1)),y);opt.zero_grad();loss.backward();opt.step();sch.step()
    print(e,round(loss.item(),4),round(time.time()-t0),'s',flush=True)
# Layer by layer: weights by output, then biases. Read by rust/core/src/shapes.rs.
np.concatenate([v.numpy().ravel() for v in net.state_dict().values()]).astype('<f4').tofile(sys.argv[3])
with torch.no_grad(): pr=net(N.flatten(1)).softmax(1).numpy()
t=torch.from_numpy(np.where((S==2))[0]);y=Yt[t].numpy()
for noise in(0,.03,.06):
    torch.manual_seed(5)
    with torch.no_grad(): q=net(norm(N[t]+torch.randn_like(N[t])*noise).flatten(1)).softmax(1).numpy()
    k=q.argmax(1);k[q.max(1)<.88]=0
    print('noise',noise,'recognized',*(f'{(k[y==c]==c).mean()*100:.2f}' for c in range(1,C)),'false',f'{(k[y==0]!=0).mean()*100:.3f}',flush=True)
