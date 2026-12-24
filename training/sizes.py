# Reads only the headers of some pictures inside the remote zips, to learn their shape.
import zipfile, io, json, sys, struct, subprocess, random, collections, concurrent.futures as cf
import numpy as np
B='https://rndml-team-cv.obs.ru-moscow-1.hc.sbercloud.ru/datasets/hagrid/hagrid_dataset_new_554800/hagrid_dataset/'
def get(u,a,b):
    if b-a>1_500_000:
        return b''.join(get(u,i,min(b,i+999_999)) for i in range(a,b+1,1_000_000))
    for _ in range(5):
        d=subprocess.run(['curl','-sS','-m','20','-r',f'{a}-{b}',u],capture_output=True).stdout
        if len(d)==b-a+1: return d
    return b''
def size(u):
    for _ in range(4):
        h=subprocess.run(['curl','-sSI','-m','30',u],capture_output=True,text=True).stdout.lower().split('content-length:')
        if len(h)>1: return int(h[-1].split()[0])
    raise SystemExit('no size: '+h[0])
class R(io.RawIOBase):
    def __init__(s,u): s.u=u;s.n=size(u);s.p=0;s.t0=s.n-9_000_000;s.t=get(u,s.t0,s.n-1)
    def seekable(s): return True
    def readable(s): return True
    def seek(s,o,w=0): s.p=o if w==0 else (s.p if w==1 else s.n)+o; return s.p
    def tell(s): return s.p
    def read(s,n=-1):
        e=s.n if n<0 else min(s.n,s.p+n)
        d=s.t[s.p-s.t0:e-s.t0] if s.p>=s.t0 else get(s.u,s.p,e-1)
        s.p=e; return d
def jpeg(b):
    i=2
    while i+9<len(b):
        if b[i]!=255: return None
        m=b[i+1]; n=struct.unpack('>H',b[i+2:i+4])[0]
        if m in (0xC0,0xC1,0xC2): h,w=struct.unpack('>HH',b[i+5:i+9]); return w,h
        i+=2+n
out={}
ann=zipfile.ZipFile(sys.argv[1])
for g in ['palm','fist','like']:
    u=B+g+'.zip'; z=zipfile.ZipFile(R(u)); info={i.filename.split('/')[-1].split('.')[0]:i for i in z.infolist()}
    d=json.load(ann.open(f'annotations/test/{g}.json')); ids=[k for k in d if k in info]; random.seed(1); random.shuffle(ids)
    def one(k):
        i=info[k]; b=get(u,i.header_offset,i.header_offset+30000)
        if len(b)<20000: return k,None
        n,x=struct.unpack('<HH',b[26:30]); raw=b[30+n+x:]
        if i.compress_type==8:
            import zlib; raw=zlib.decompressobj(-15).decompress(raw)
        s=jpeg(raw); return k,s
    with cf.ThreadPoolExecutor(8) as ex:
        for k,s in ex.map(one,ids[:100]):
            if s: out[k]=(s,d[k])
    print(g,len(ids),len(out),flush=True)
print(collections.Counter(tuple(s) for s,_ in out.values()).most_common(12))
json.dump(out,open(sys.argv[2],'w'))
