# Real hands in space, seen from other sides: which signs survive?
import numpy as np,pickle,sys
W=np.fromfile(sys.argv[1] if len(sys.argv)>1 else 'rust/core/src/shapes.bin','<f4');sz=[42,1024,1024,128,48,9];M=[];o=0
for i,j in zip(sz,sz[1:]): M.append((W[o:o+i*j].reshape(j,i),W[o+i*j:o+i*j+j]));o+=i*j+j
def net(P):
    pl=np.maximum(np.linalg.norm(P[:,0]-P[:,9],axis=1),1.3*np.linalg.norm(P[:,5]-P[:,17],axis=1));x=((P-(P[:,:1]+P[:,9:10])/2)/pl[:,None,None]).reshape(len(P),-1)
    for k,(w,b) in enumerate(M):
        x=x@w.T+b
        if k<4: x=np.maximum(x,0)
    x=np.exp(x-x.max(1,keepdims=True));return x/x.sum(1,keepdims=True)
Y=pickle.load(open('ds/all.pkl','rb'))[1];w=Y[:,63:126].reshape(-1,21,3).astype('f8')
# crops are turned upright, so give each sign its usual tilt back
ref=np.fromfile('rust/core/src/shapes.bin','<f4')
def turn(p,yaw,pitch,roll):
    y,q,r=np.radians([yaw,pitch,roll]);X=p@np.array([[np.cos(y),0,np.sin(y)],[0,1,0],[-np.sin(y),0,np.cos(y)]]).T@np.array([[1,0,0],[0,np.cos(q),-np.sin(q)],[0,np.sin(q),np.cos(q)]]).T
    return X@np.array([[np.cos(r),-np.sin(r),0],[np.sin(r),np.cos(r),0],[0,0,1]]).T
if __name__=='__main__':
    lab=np.full(len(w),-1)
    for c,rolls in((6,(-50,0,50)),(7,(0,)),(8,(0,)),(5,(-100,100)),(4,(-70,70)),(1,(0,)),(2,(0,)),(3,(0,))):
        best=np.max([net(turn(w,0,0,r)[...,:2])[:,c] for r in rolls],0);lab[(best>.97)&(lab<0)]=c
    np.save('lab.npy',lab);print('hands per sign',np.bincount(lab+1)[1:])
    for c,n,rolls in((6,'phone',(-90,-60,-30,0,30,60,90)),(7,'horns',(-30,0,30)),(8,'three',(-30,0,30)),(1,'palm',(0,)),(2,'V',(-30,0,30)),(3,'fist',(-30,0,30))):
        p=w[lab==c][:400];print(n,'rows: pitch -40,-20,0,20,40; columns: yaw -50,-25,0,25,50')
        for q in(-40,-20,0,20,40): print('   ',[int(100*np.mean([(net(turn(p,y,q,r)[...,:2])[:,c]>.88).mean() for r in rolls])) for y in(-50,-25,0,25,50)])
