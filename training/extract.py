import zipfile, json, sys, collections, numpy as np
z=zipfile.ZipFile(sys.argv[1])
names=[n for n in z.namelist() if n.endswith('.json') and 'checkpoint' not in n]
X=[];L=[];S=[];U=[];M=collections.Counter();keys=None;users={};labels={}
for n in names:
    d=json.load(z.open(n)); split=n.split('/')[1]
    for r in d.values():
        if keys is None:
            keys=1; print({k:v for k,v in r.items() if k!='hand_landmarks'})
        for lab,lm in zip(r['labels'], r.get('hand_landmarks') or []):
            if len(lm)!=21: M['empty']+=1; continue
            X.append(np.asarray(lm,np.float32)[:,:2]); L.append(labels.setdefault(lab,len(labels)))
            S.append({'train':0,'val':1,'test':2}[split]); U.append(users.setdefault(r['user_id'],len(users)))
    del d
X=np.stack(X);L=np.array(L);S=np.array(S);U=np.array(U)
np.savez(sys.argv[2],X=X,L=L,S=S,U=U,names=np.array(list(labels)))
print(X.shape,M,len(users))
for n,i in labels.items(): print(n,[int(((L==i)&(S==s)).sum()) for s in range(3)])
u=[set(U[S==s].tolist()) for s in range(3)]
print('people in both train and test',len(u[0]&u[2]),'train and val',len(u[0]&u[1]))
