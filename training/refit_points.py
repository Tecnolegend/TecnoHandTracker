"""Trains the last layers of hand_points_compact.tflite again, so its points agree with the exact model.

    python refit_points.py hand_landmarker.task hand_points_compact.tflite crops.npy

Rounding to 8 bits shifts what the last layers get. Depth suffered most: touching fingertips measured
0.3 palm lengths apart. crops.npy holds 224x224 RGB pictures of hands (uint8), also turned, mirrored
and dark ones. A few thousand are enough, as the weights are only pulled away from where they were
(ridge regression). Prints how well it does on a fifth of the pictures that it was not trained with;
they should not come from the same photos, so keep each photo's pictures together in the file.

Python 3.13, ai-edge-litert 2.3.0. Needs the file `exact.tflite` that compact_points.py calls
`with_float32(...)`, so it is made here in the same way.
"""

import re
import sys
import zipfile

import numpy as np
from ai_edge_litert.interpreter import Interpreter

task, path, crops = sys.argv[1:]
source = open(__file__.replace("refit_points", "compact_points")).read()
exec(re.split(r"\ntask, crops, out", source)[0].split('"""', 2)[2])  # load, save, with_float32
with zipfile.ZipFile(task) as z:
    save(with_float32(z.read("hand_landmarks_detector.tflite")), "exact.tflite")
X = np.load(crops)
SPACE, FLAT = 3, 0  # Places of the two outputs with 21 points.


def run(name, inside):
    i = Interpreter(name, num_threads=2, experimental_preserve_all_tensors=inside)
    i.allocate_tensors()
    out, features = i.get_output_details(), []
    ends = {int(o["outputs"][0]): o for o in i._get_ops_details() if o["op_name"] == "FULLY_CONNECTED"}
    result = {SPACE: [], FLAT: []}
    for x in X:
        i.set_tensor(i.get_input_details()[0]["index"], x[None].astype(np.float32) / 255)
        i.invoke()
        for k in result:
            result[k].append(i.get_tensor(out[k]["index"]).ravel().copy())
        if inside:
            features.append(i.get_tensor(ends[out[SPACE]["index"]]["inputs"][0]).ravel().copy())
    layers = {k: [i.get_tensor(ends[out[k]["index"]]["inputs"][n]).copy() for n in (1, 2)] for k in result} if inside else None
    return {k: np.array(v) for k, v in result.items()}, np.array(features, np.float64), layers


exact, _, _ = run("exact.tflite", False)
now, features, layers = run(path, True)
A = np.c_[features, np.ones(len(X))]


def fit(rows, k):
    x = A[rows]
    square = x.T @ x
    keep = np.r_[np.full(features.shape[1], np.trace(square) / len(square)), 1e-9]
    return np.linalg.solve(square + np.diag(keep), x.T @ (exact[k] - now[k])[rows])


held = np.arange(len(X)) >= len(X) * 4 // 5
for k in (SPACE, FLAT):
    after = now[k] + A @ fit(~held, k)
    print("median error", *(np.median(np.abs(v - exact[k])[held]) for v in (now[k], after)))

data = open(path, "rb").read()
for k, (weights, bias) in layers.items():
    change = fit(np.ones(len(X), bool), k)
    for old, new in ((weights, weights + change[:-1].T), (bias, bias + change[-1])):
        old = old.astype("<f4").tobytes()
        assert data.count(old) == 1
        data = data.replace(old, new.astype("<f4").tobytes())
open(path, "wb").write(data)
