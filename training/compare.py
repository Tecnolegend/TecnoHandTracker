"""Compares networks on people who were not in the training, also at the same rate of false alarms.

    python compare.py hands.npz aspect.npy a.bin 512,384,192,48 b.bin 1024,1024,128,48
"""

import sys

import numpy as np

CLASS = {"palm": 1, "stop": 1, "stop_inverted": 1, "four": 1, "peace": 2, "peace_inverted": 2, "two_up": 2,
         "two_up_inverted": 2, "three2": 2, "fist": 3, "like": 4, "dislike": 5, "call": 6, "rock": 7, "three": 8}
NAMES = "palm V fist up down phone horns three".split()
SURE = 0.88


def norm(p):
    def d(i, j):
        return np.linalg.norm(p[:, i] - p[:, j], axis=1)

    size = np.maximum(d(0, 9), 1.3 * d(5, 17)).clip(1e-6)
    return (p - (p[:, 0:1] + p[:, 9:10]) / 2) / size[:, None, None]


def load(path, sizes):
    raw, at, n, out = np.fromfile(path, "<f4"), 0, 42, []
    for h in [*map(int, sizes.split(",")), len(NAMES) + 1]:
        w = raw[at:at + n * h].reshape(h, n)
        at += n * h
        out.append((w, raw[at:at + h]))
        at, n = at + h, h
    assert at == len(raw), f"{path} has other sizes"
    return out


def run(net, x):
    for i, (w, b) in enumerate(net):
        x = x @ w.T + b
        if i < len(net) - 1:
            x = x.clip(0)
    x = np.exp(x - x.max(1, keepdims=True))
    return x / x.sum(1, keepdims=True)


d = np.load(sys.argv[1])
names, points = list(d["names"]), d["X"].copy()
points[..., 0] *= np.load(sys.argv[2])[:, None]
test = np.where(d["S"] == 2)[0]
y = np.array([CLASS.get(n, 0) for n in names])[d["L"][test]]
points = norm(points[test])
nets = [(p, load(p, s)) for p, s in zip(sys.argv[3::2], sys.argv[4::2])]
for noise in (0, 0.03, 0.06):
    x = norm(points + np.random.default_rng(5).normal(0, noise, points.shape).astype("f4")).reshape(len(points), -1)
    for path, net in nets:
        q = np.concatenate([run(net, x[i:i + 20000]) for i in range(0, len(x), 20000)])
        kind, sure = q.argmax(1), q.max(1)
        # The limit at which one in a thousand other gestures passes for a shape.
        fair = np.quantile(np.where(kind != 0, sure, 0)[y == 0], 0.999)
        for limit in (SURE, fair):
            k = np.where(sure > limit, kind, 0)
            right = " ".join(f"{(k[y == c] == c).mean() * 100:6.2f}" for c in range(1, len(NAMES) + 1))
            wrong = (k[y == 0] != 0).mean() * 100
            print(f"noise {noise:4} {path:14} limit {limit:.3f}: {" ".join(f"{n:>6}" for n in NAMES)}\n{"":32}{right}  false {wrong:.3f} %", flush=True)
