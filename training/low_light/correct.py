# Corrects the last layers of an 8-bit model with the clean pictures' points: refit.py in.tflite out.tflite own(0/1)
import sys;src,dst,own=sys.argv[1:];sys.argv=['x','224','0','-','x','0'];exec(open('ds/train.py').read().split("if __name__")[0])
from ai_edge_litert.interpreter import Interpreter
rng=np.random.default_rng(5);tr=np.flatnonzero(~hold);te=np.flatnonzero(hold)[:300];cut=len(O)*7//10
P=[(X[i],Y[i]) for i in rng.choice(tr,5200,False)]
if own=='1': P+=[(O[i],OY[i]) for i in rng.integers(0,cut,1400)]
def light(i): return [None,None,.3,.08,.025][i%5]
def data(P,s): return [make(b,y,s+i,False,light(i)) for i,(b,y) in enumerate(P)]
class M:
    def __init__(s,m):
        s.i=Interpreter(m,num_threads=2,experimental_preserve_all_tensors=True);s.i.allocate_tensors();s.o=s.i.get_output_details();s.e={int(o['outputs'][0]):o for o in s.i._get_ops_details() if o['op_name']=='FULLY_CONNECTED'};s.f=s.e[s.o[3]['index']]['inputs'][0]
    def run(s,D):
        F=[];A=[];B=[]
        for x,_ in D: s.i.set_tensor(s.i.get_input_details()[0]['index'],np.ascontiguousarray(x.transpose(1,2,0))[None].astype('f4'));s.i.invoke();F.append(s.i.get_tensor(s.f).ravel().copy());A.append(s.i.get_tensor(s.o[0]['index']).ravel().copy());B.append(s.i.get_tensor(s.o[3]['index']).ravel().copy())
        return np.array(F,'f8'),np.array(A),np.array(B)
def want(D): y=np.array([d[1] for d in D]);f=np.concatenate([y[:,:42].reshape(-1,21,2),y[:,42:63,None]],2).reshape(-1,63);return f,y[:,63:126]
g=lambda w:np.stack([np.linalg.norm(w.reshape(-1,21,3)[:,a]-w.reshape(-1,21,3)[:,b],axis=1)/np.linalg.norm(w.reshape(-1,21,3)[:,9]-w.reshape(-1,21,3)[:,0],axis=1) for a,b in((8,12),(4,8))],1)
Tst={'new hands':data([(X[i],Y[i]) for i in te],9000),'video':data([(b,y) for b,y in zip(O[cut:],OY[cut:])][:300],8000)}
def show(n,m):
    for k,D in Tst.items():
        _,A,B=m.run(D);f,w=want(D);d=g(B)-g(w);tip=np.linalg.norm(A.reshape(-1,21,3)[:,8,:2]-f.reshape(-1,21,3)[:,8,:2],axis=1)/np.linalg.norm(f.reshape(-1,21,3)[:,9,:2]-f.reshape(-1,21,3)[:,0,:2],axis=1)*100
        print(n,k,'tip %.1f | index-middle gap: shift %.3f error %.3f | thumb-index: shift %.3f error %.3f'%(np.median(tip),np.median(d[:,0]),np.median(abs(d[:,0])),np.median(d[:,1]),np.median(abs(d[:,1]))),flush=True)
C='app/src/main/assets/hand_points_compact.tflite';show('app now',M(C));m=M(src);show('new',m)
D=data(P,100);F,A,B=m.run(D);f,w=want(D);Z=np.c_[F,np.ones(len(F))];q=Z.T@Z;q+=np.diag(np.r_[np.full(F.shape[1],np.trace(q)/len(q)),1e-9]);raw=open(src,'rb').read()
for k,now,goal in((3,B,w),):
    c=np.linalg.solve(q,Z.T@(goal-now));op=m.e[m.o[k]['index']]
    for j,ch in((1,c[:-1].T),(2,c[-1])):
        old=m.i.get_tensor(op['inputs'][j]).copy();b=old.astype('<f4').tobytes();assert raw.count(b)==1;raw=raw.replace(b,(old+ch).astype('<f4').tobytes())
open(dst,'wb').write(raw);show('new, corrected',M(dst))
