# Whole pictures of people with hands: get.py me of. None of the test photos.
import sys;me,of=int(sys.argv[1]),int(sys.argv[2]);sys.argv=['x','0','1','1'];exec(open('ds/get.py').read().split("class Palm")[0])
import pickle,hashlib
bad={hashlib.md5(b).digest() for v in pickle.load(open('sg/photos.pkl','rb')).values() for b in v}
L=[f for f in json.load(urllib.request.urlopen('https://huggingface.co/api/datasets/Jayabalambika/hagrid-classification-512p-dataset/tree/main/data?limit=100')) if f['path'].endswith('.parquet')]
rng=np.random.default_rng(500+me);X=[];skip=0
for f in L[me::of]:
    pf=pq.ParquetFile(pa.PythonFile(H(U+f['path'],f['size']),mode='r'))
    for g in rng.permutation(pf.num_row_groups)[:2]:
        for r in pf.read_row_group(int(g),columns=['image']).to_pylist():
            b=r['image']['bytes']
            if hashlib.md5(b).digest() in bad: skip+=1;continue
            im=cv2.imdecode(np.frombuffer(b,np.uint8),1);h,w=im.shape[:2];s=384/max(h,w)
            X.append(cv2.imencode('.jpg',cv2.resize(im,None,fx=s,fy=s,interpolation=cv2.INTER_AREA),[1,90])[1].tobytes())
    print(f['path'][-40:-30],len(X),skip,sum(map(len,X))>>20,'MB',flush=True)
pickle.dump(X,open(f'fd/{me}.pkl','wb'));print('done')
