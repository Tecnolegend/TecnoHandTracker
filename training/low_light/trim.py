# Drops what the quantizer leaves behind: clean.py in out
import sys,re;sys.path.append('tfl/lib/python3.13/site-packages')
exec(re.split(r"\ntask, crops, out",open('training/compact_points.py').read())[0].split('"""',2)[2])
a,b=sys.argv[1:];raw=open(a,'rb').read();m=load(raw)
for x in m.buffers:
    if x.offset and x.offset>1: x.data=np.frombuffer(raw[x.offset:x.offset+x.size],np.uint8)  # the quantizer keeps them behind the file
    x.offset=x.size=0
g=m.subgraphs[0]  # 16-bit copies nobody uses
used=sorted({int(i) for op in g.operators for i in [*op.inputs,*op.outputs] if i>=0});place={o:n for n,o in enumerate(used)}|{-1:-1}
for x in [*g.operators,g]: x.inputs,x.outputs=([place[int(i)] for i in side] for side in(x.inputs,x.outputs))
for sig in m.signatureDefs or []:
    for e in [*sig.inputs,*sig.outputs]: e.tensorIndex=place[e.tensorIndex]
g.tensors=[g.tensors[i] for i in used]
save(m,b)
