# Goes on training the sign network with hands seen from many sides. train.py out.bin epochs [views]
import numpy as np,torch,time,sys,pickle,os
from torch import nn
torch.set_num_threads(int(os.environ.get('TH','2')));torch.manual_seed(1);np.random.seed(1)
out,E=sys.argv[1],int(sys.argv[2]);R='rust/core/src/shapes.bin'
d=np.load('hagrid/hands.npz');X,L,S,names=d['X'],d['L'],d['S'],list(d['names']);a=np.load('hagrid/aspect.npy')
cls={'palm':1,'stop':1,'stop_inverted':1,'four':1,'peace':2,'peace_inverted':2,'two_up':2,'two_up_inverted':2,'three2':2,'fist':3,'like':4,'dislike':5,'call':6,'rock':7,'three':8}
Y=np.array([cls.get(n,0) for n in names])[L];P=X.copy();P[...,0]*=a[:,None];C=9
def norm(P):
    D=lambda i,j:(P[:,i]-P[:,j]).norm(dim=1);s=torch.maximum(D(0,9),1.3*D(5,17)).clamp_min(1e-6);return (P-(P[:,0:1]+P[:,9:10])/2)/s[:,None,None]
def turn(p,by):
    c,s=by.cos()[:,None],by.sin()[:,None];return torch.stack([p[...,0]*c-p[...,1]*s,p[...,0]*s+p[...,1]*c],-1)
flip=lambda p:torch.stack([p[...,0]*(torch.randint(0,2,(len(p),1))*2-1),p[...,1]],-1)
def rolls(y):
    # The phone sign means the same at every tilt, so nothing else may look like it when it is tilted. Thumb up and down do not.
    n=len(y);r=torch.randn(n)*.2;u=(torch.rand(n)*2-1)*2.0;w=torch.randn(n)*.4
    r=torch.where((y==4)|(y==5),torch.randn(n)*.4,r);r=torch.where((y==6)&(torch.rand(n)<.7),u,r);r=torch.where((y==0)&(torch.rand(n)<.35),u,r)
    return torch.where((y>=1)&(y<=3)|(y>=7),torch.where(torch.rand(n)<.4,w,r),r)
def shake(p): return norm(p+torch.randn_like(p)*torch.rand(len(p),1,1)*.07)
T=norm(torch.from_numpy(P));Yt=torch.from_numpy(Y);tr=np.flatnonzero(S==0)
G=norm(torch.from_numpy(np.loadtxt('hagrid/grips.txt',dtype=np.float32).reshape(-1,21,2)))
# In space: the same hands from other sides. Every fifth is kept for the test.
YY=pickle.load(open('ds/all.pkl','rb'))[1];w3=torch.from_numpy(YY[:,63:126].reshape(-1,21,3).copy());l3=torch.from_numpy(np.load('lab3.npy'));up=torch.from_numpy(np.load('up3.npy'))
use=np.flatnonzero((l3.numpy()>=0)&(np.arange(len(l3))%5!=0));cnt=np.bincount(l3.numpy()[use],minlength=C);pw=torch.from_numpy(np.where(l3.numpy()[use]==0,.35/cnt[0],.08/np.maximum(cnt[l3.numpy()[use]],1)));print('hands in space',cnt)
def view(n):
    k=torch.from_numpy(use)[torch.multinomial(pw,n,True)];y=l3[k];p=w3[k];yaw=torch.randn(n)*.45;q=torch.randn(n)*torch.where((y==1)|(y==2)|(y==0),.22,.3)
    x=p[...,0]*yaw.cos()[:,None]+p[...,2]*yaw.sin()[:,None];z=-p[...,0]*yaw.sin()[:,None]+p[...,2]*yaw.cos()[:,None];yy=p[...,1]*q.cos()[:,None]-z*q.sin()[:,None]
    return turn(torch.stack([x,yy],-1),up[k]+rolls(y)*torch.where(y==6,1.,1.)),y
O=np.load('own.npz') if os.path.exists('own.npz') else None
if O is not None: OP=norm(torch.from_numpy(O['P']).float());OY=torch.from_numpy(O['Y']).long();OW=1/torch.bincount(OY,minlength=C).clamp_min(4).float()[OY]
print('own hand',O is not None)
sz=[42,1024,1024,128,48,9];Wt=np.fromfile(R,'<f4');mods=[];o=0
for i,j in zip(sz,sz[1:]):
    m=nn.Linear(i,j);m.weight.data=torch.tensor(Wt[o:o+i*j].reshape(j,i));m.bias.data=torch.tensor(Wt[o+i*j:o+i*j+j]);o+=i*j+j;mods+=[m,nn.ReLU()]
net=nn.Sequential(*mods[:-1]);B=1536;steps=E*(len(tr)//B);opt=torch.optim.AdamW(net.parameters(),1e-3,weight_decay=1e-4);sch=torch.optim.lr_scheduler.OneCycleLR(opt,1.5e-3,total_steps=steps,pct_start=.1);lf=nn.CrossEntropyLoss(label_smoothing=.02);t0=time.time()
for e in range(E):
    od=torch.from_numpy(np.random.permutation(tr))
    for i in range(len(tr)//B):
        b=od[i*B:i*B+B];y=Yt[b];p=T[b].clone();p[...,0]*=torch.exp(torch.randn(B,1)*.07);x1=shake(flip(turn(p,rolls(y))))
        v,yv=view(500);g=G[torch.randint(0,len(G),(200,))];xs=[x1,shake(flip(norm(v))),shake(flip(turn(g+torch.randn_like(g)*.05,torch.randn(200)*.3)))];ys=[y,yv,torch.zeros(200,dtype=torch.long)]
        if O is not None: k=torch.multinomial(OW,120,True);xs.append(shake(flip(turn(OP[k],torch.randn(120)*.2))));ys.append(OY[k])
        loss=lf(net(torch.cat(xs).flatten(1)),torch.cat(ys));opt.zero_grad();loss.backward();opt.step();sch.step()
    print(e,round(loss.item(),4),round(time.time()-t0),'s',flush=True);np.concatenate([v.detach().numpy().ravel() for v in net.state_dict().values()]).astype('<f4').tofile(out)
