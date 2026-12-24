import numpy as np,sys,torch,time
from torch import nn
torch.set_num_threads(2);torch.manual_seed(1);np.random.seed(1)
d=np.load(sys.argv[1]);X,L,S,names=d['X'],d['L'],d['S'],list(d['names']);a=np.load(sys.argv[2])
cls={'palm':1,'stop':1,'stop_inverted':1,'peace':2,'peace_inverted':2,'fist':3,'like':4,'four':1,'two_up':2,'two_up_inverted':2,'three2':2}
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
    t=torch.randn(n)*.17;c,s=t.cos(),t.sin()
    p=torch.stack([p[...,0]*c[:,None]-p[...,1]*s[:,None],p[...,0]*s[:,None]+p[...,1]*c[:,None]],-1)
    return norm(p+torch.randn_like(p)*.015)
T=torch.from_numpy(P);Yt=torch.from_numpy(Y)
# The app's own clicking and scrolling grips are not in the data and must not look like a pose.
G=torch.from_numpy(np.loadtxt(sys.argv[5],dtype=np.float32).reshape(-1,21,2))
tr=np.where((S==0)&(Y>=0))[0]; N=norm(T)
H=(48,32);net=nn.Sequential(nn.Linear(42,H[0]),nn.ReLU(),nn.Linear(H[0],H[1]),nn.ReLU(),nn.Linear(H[1],5))
print('weights',sum(p.numel() for p in net.parameters()))
E=int(sys.argv[4]);B=2048;steps=E*(len(tr)//B);opt=torch.optim.AdamW(net.parameters(),3e-3,weight_decay=1e-4)
sch=torch.optim.lr_scheduler.OneCycleLR(opt,6e-3,total_steps=steps);lf=nn.CrossEntropyLoss(label_smoothing=.02)
t0=time.time()
for e in range(E):
    o=torch.from_numpy(np.random.permutation(tr))
    for i in range(len(tr)//B):
        b=o[i*B:(i+1)*B];g=G[torch.randint(0,len(G),(200,))]
        g=g+torch.randn_like(g)*.05
        x=torch.cat([aug(N[b]),aug(norm(g))]);y=torch.cat([Yt[b],torch.zeros(200,dtype=torch.long)])
        loss=lf(net(x.flatten(1)),y);opt.zero_grad();loss.backward();opt.step();sch.step()
    print(e,round(loss.item(),4),round(time.time()-t0),'s',flush=True)
# Layer by layer: weights by output, then biases. Read by rust/core/src/shapes.rs.
np.concatenate([v.numpy().ravel() for v in net.state_dict().values()]).astype('<f4').tofile(sys.argv[3])
with torch.no_grad(): pr=net(N.flatten(1)).softmax(1).numpy()
t=S==2;l=L[t];q=pr[t];k=q.argmax(1);k[q.max(1)<.8]=0
print('%-16s none palm vict fist thumb'%'')
for i,n in enumerate(names): print('%-16s'%n,*(f'{(k[l==i]==c).mean()*100:5.1f}' for c in range(5)))
