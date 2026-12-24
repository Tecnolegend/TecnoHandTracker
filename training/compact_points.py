"""Makes hand_points_compact.tflite: MediaPipe's hand landmark model with 8-bit numbers.

    python compact_points.py hand_landmarker.task crops.npy hand_points_compact.tflite

crops.npy holds 224x224 RGB pictures of hands (uint8), cut out like the app does it. They are only used
to measure how large the numbers inside the model get. The last layers keep exact numbers: rounded
to 8 bits, the points would jump in steps of more than a camera pixel.

Python 3.13, ai-edge-litert 2.3.0, ai-edge-quantizer 0.10.1.
"""

import sys
import zipfile

import flatbuffers
import numpy as np
from ai_edge_litert import schema_py_generated as t
from ai_edge_quantizer import quantizer, recipe

EXACT = ("FULLY_CONNECTED", "LOGISTIC", "INPUT", "OUTPUT")


def load(data):
    return t.ModelT.InitFromObj(t.Model.GetRootAsModel(data, 0))


def save(model, path):
    used = {0} | {x.buffer for g in model.subgraphs for x in g.tensors} | {m.buffer for m in model.metadata or []}
    for i, b in enumerate(model.buffers):
        if i not in used:
            b.data = None
    f = flatbuffers.Builder(1 << 24)
    f.Finish(model.Pack(f), b"TFL3")
    with open(path, "wb") as out:
        out.write(bytes(f.Output()))


def with_float32(data):
    """The weights are stored with 16 bits and unpacked by a layer of their own."""
    model = load(data)
    g = model.subgraphs[0]
    keep = []
    for op in g.operators:
        a = g.tensors[op.inputs[0]]
        code = model.operatorCodes[op.opcodeIndex].builtinCode
        if code != t.BuiltinOperator.DEQUANTIZE or a.type != t.TensorType.FLOAT16:
            keep.append(op)
            continue
        half = np.frombuffer(np.asarray(model.buffers[a.buffer].data, np.uint8).tobytes(), np.float16)
        new = t.BufferT()
        new.data = np.frombuffer(half.astype(np.float32).tobytes(), np.uint8)
        model.buffers.append(new)
        g.tensors[op.outputs[0]].buffer = len(model.buffers) - 1
    g.operators = keep

    # The tensors with 16 bits are no longer needed, and large.
    used = sorted({int(i) for op in keep for i in [*op.inputs, *op.outputs] if i >= 0})
    place = {old: new for new, old in enumerate(used)} | {-1: -1}
    for x in [*keep, g]:
        x.inputs, x.outputs = ([place[int(i)] for i in side] for side in (x.inputs, x.outputs))
    g.tensors = [g.tensors[i] for i in used]

    def entry(name, index):
        x = t.TensorMapT()
        x.name, x.tensorIndex = name, int(index)
        return x

    s = t.SignatureDefT()
    s.signatureKey, s.subgraphIndex = "serving_default", 0
    s.inputs = [entry("image", g.inputs[0])]
    s.outputs = [entry(f"o{i}", x) for i, x in enumerate(g.outputs)]
    model.signatureDefs, model.metadata = [s], None
    return model


task, crops, out = sys.argv[1:]
with zipfile.ZipFile(task) as z:
    save(with_float32(z.read("hand_landmarks_detector.tflite")), out)
rules = recipe.static_wi8_ai8() + [
    dict(regex=".*", operation=o, algorithm_key="no_quantize", op_config={}) for o in EXACT
]
q = quantizer.Quantizer(out, rules)
seen = q.calibrate({"serving_default": [{"image": x[None].astype(np.float32) / 255} for x in np.load(crops)]})
q.quantize(seen).export_model(out, overwrite=True)
