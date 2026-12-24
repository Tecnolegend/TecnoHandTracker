import numpy as np, json, sys
d=np.load(sys.argv[1]); X,L,S,U,names=(d[k] for k in('X','L','S','U','names')); names=list(names)
A=np.array([9/16,3/4,1,4/3,16/9])
v=X[:,9]-X[:,0]; w=X[:,17]-X[:,5]
flat=[names.index(n) for n in ('palm','stop','stop_inverted','peace','three2','four','rock','two_up','two_up_inverted','peace_inverted','one','three')]
ok=np.isin(L,flat)&(np.abs(v[:,0])<.35*np.abs(v[:,1]))
r=np.abs(w[:,0])/np.maximum(np.abs(v[:,1]),1e-6)
n=U.max()+1; idx=np.where(ok)[0]; o=idx[np.lexsort((r[idx],U[idx]))]; u,st,c=np.unique(U[o],return_index=True,return_counts=True)
med=np.full(n,np.nan); med[u]=r[o[st+c//2]]
cnt=np.zeros(n,int); cnt[u]=c
key={(round(float(a),6),round(float(b),6)):i for i,(a,b) in enumerate(X[S==2][:,0])}; ti=np.where(S==2)[0]
T=[];E=[]
for (W,H),rec in json.load(open(sys.argv[2])).values():
    for lm,l in zip(rec['hand_landmarks'],rec['labels']):
        if len(lm)==21:
            i=key.get((round(float(np.float32(lm[0][0])),6),round(float(np.float32(lm[0][1])),6)))
            if i is not None: T.append(W/H);E.append(ti[i]);break
T=np.array(T);E=np.array(E);print('matched',len(T))
m=med[U[E]];g=~np.isnan(m);k=np.median(T[g]*m[g]);print('width/length of a palm',k,'persons without estimate',np.isnan(med).mean())
est=np.where(np.isnan(med),.75,k/med)
a=A[np.abs(np.log(est[:,None]/A)).argmin(1)]
true=A[np.abs(np.log(T[:,None]/A)).argmin(1)]
print('same shape',(a[U[E]]==true).mean(),'orientation right',((a[U[E]]<1)==(true<1)).mean(),'always 3:4',(true==.75).mean())
print('error of est percentiles',np.percentile(np.abs(np.log(est[U[E]]/T)),[50,75,90,95]).round(3))
near=np.abs(np.log(a[U[E]]/T)); print('error of picked',np.percentile(near,[50,75,90,95]).round(3))
print('all',{round(float(q),2):int((a==q).sum()) for q in A})
np.save(sys.argv[3],a[U].astype(np.float32))
