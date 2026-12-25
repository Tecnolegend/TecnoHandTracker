# Names the sign of every hand in space, with the network that knows the usual tilts. up3: the turn it was seen at.
import sys;sys.argv=['x'];exec(open('view.py').read().split("if __name__")[0])
A=[(0,r) for r in range(-90,91,15)];q=np.stack([net(turn(w,0,0,r)[...,:2]) for _,r in A],1);r_=np.array([r for _,r in A])
lab=np.full(len(w),-1);up=np.zeros(len(w),'f4');usual={1:30,2:45,3:35,4:90,5:0,6:90,7:30,8:30}
for c,lim in usual.items():
    if c==5: continue
    s=np.where(np.abs(r_)<=lim,q[:,:,c],0);b=s.max(1);k=(b>.98)&(b>np.where(lab>=0,.999,0));lab[k]=c
    if c==4: up[k]=np.radians(r_[s.argmax(1)[k]])
none=q[:,:,1:].max((1,2))<.3;lab[none]=0
np.save('lab3.npy',lab);np.save('up3.npy',up);print(np.bincount(lab+1))
