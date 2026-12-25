# weights of the lite network -> npz for torch
import sys,numpy as np
from ai_edge_litert import schema_py_generated as t
m=t.ModelT.InitFromObj(t.Model.GetRootAsModel(open('own/full.tflite','rb').read(),0));g=m.subgraphs[0];B=t.BuiltinOperator
d={};ops=[]
W=lambda i:np.frombuffer(bytes(bytearray(m.buffers[g.tensors[i].buffer].data)),np.float32).reshape(g.tensors[i].shape)
for o in g.operators:
    c=m.operatorCodes[o.opcodeIndex].builtinCode;i=[int(x) for x in o.inputs];b=o.builtinOptions;y=int(o.outputs[0])
    if c in(B.CONV_2D,B.DEPTHWISE_CONV_2D): d[f'w{i[1]}']=W(i[1]);d[f'w{i[2]}']=W(i[2]);ops.append(('dw' if c==B.DEPTHWISE_CONV_2D else 'c',i[0],y,i[1],i[2],b.strideW,b.fusedActivationFunction))
    elif c==B.ADD: ops.append(('add',i[0],y,i[1],0,0,0))
    elif c==B.MAX_POOL_2D: ops.append(('pool',i[0],y,0,0,0,0))
    elif c==B.MEAN: ops.append(('mean',i[0],y,0,0,0,0))
    elif c==B.FULLY_CONNECTED: d[f'w{i[1]}']=W(i[1]);d[f'w{i[2]}']=W(i[2]);ops.append(('fc',i[0],y,i[1],i[2],0,0))
import json;d['ops']=np.array(json.dumps([[q if isinstance(q,str) else int(q) for q in o] for o in ops]));np.savez('ds/big.npz',**d)

from ai_edge_litert.interpreter import Interpreter
i=Interpreter('own/full.tflite');i.allocate_tensors();i.set_tensor(0,(np.load('ds/probe.npy')[:1]/255).astype('f4'));i.invoke();np.savez('ds/wantbig.npz',**{f'o{k}':i.get_tensor(o['index']) for k,o in enumerate(i.get_output_details())})
