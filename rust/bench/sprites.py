"""Cuts the hands out of the photos for the benchmark: python sprites.py ../../app/src/main/assets/hand_landmarker.task

Photos: MediaPipe test data, Apache 2.0. The true points are the median of what the model says about 48
turned, scaled and mirrored copies of the photo, so that no way of running it has an advantage.
Python 3.13, mediapipe, opencv. Writes hands.bin, read by src/scene.rs.
"""

import sys

import cv2
import mediapipe as mp
import numpy as np
from mediapipe.tasks.python import BaseOptions, vision

NAMES = ("pointing_up", "victory", "fist", "thumb_up")
WIDTH, HEIGHT, PALM = 200, 260, 90
BONES = [(0, 1), (1, 2), (2, 3), (3, 4), (0, 5), (5, 6), (6, 7), (7, 8), (5, 9), (9, 10), (10, 11), (11, 12),
         (9, 13), (13, 14), (14, 15), (15, 16), (13, 17), (0, 17), (17, 18), (18, 19), (19, 20)]
model = vision.HandLandmarker.create_from_options(
    vision.HandLandmarkerOptions(base_options=BaseOptions(model_asset_path=sys.argv[1]), num_hands=1))


def look(image):
    image = mp.Image(image_format=mp.ImageFormat.SRGB, data=np.ascontiguousarray(image[..., ::-1]))
    found = model.detect(image).hand_landmarks
    h, w = image.height, image.width
    return np.array([[p.x * w, p.y * h] for p in found[0]]) if found else None


out = []
for name in NAMES:
    im = cv2.imread(f"../../app/src/androidTest/assets/{name}.jpg")
    h, w = im.shape[:2]
    seen = []
    for angle in np.linspace(-20, 20, 8):
        for scale in (0.8, 1.0, 1.25):
            for mirror in (False, True):
                m = cv2.getRotationMatrix2D((w / 2, h / 2), angle, scale)
                m[:, 2] += [w * 0.25, h * 0.25]
                copy = cv2.warpAffine(im, m, (w * 3 // 2, h * 3 // 2), borderMode=cv2.BORDER_REPLICATE)
                p = look(copy[:, ::-1] if mirror else copy)
                if p is None:
                    continue
                if mirror:
                    p[:, 0] = copy.shape[1] - p[:, 0]
                seen.append(cv2.transform(p[None], cv2.invertAffineTransform(m))[0])
    p = np.median(seen, axis=0)
    spread = np.median(np.linalg.norm(np.array(seen) - p, axis=2))
    palm = np.linalg.norm(p[0] - p[9])
    mask = np.full((h, w), cv2.GC_BGD, np.uint8)
    for width, kind in ((0.5, cv2.GC_PR_BGD), (0.28, cv2.GC_PR_FGD), (0.1, cv2.GC_FGD)):
        for a, b in BONES:
            cv2.line(mask, *(tuple(int(v) for v in p[i]) for i in (a, b)), int(kind), max(int(palm * width), 1))
        if kind != cv2.GC_PR_BGD:
            cv2.fillPoly(mask, [p[[0, 1, 5, 9, 13, 17]].astype(np.int32)], int(kind))
    cv2.grabCut(im, mask, None, np.zeros((1, 65)), np.zeros((1, 65)), 5, cv2.GC_INIT_WITH_MASK)
    solid = np.isin(mask, (1, 3)).astype(np.uint8)
    n, label, stats, _ = cv2.connectedComponentsWithStats(solid)
    solid = (label == 1 + stats[1:, 4].argmax()).astype(np.float32)
    k = PALM / palm
    middle = (p.min(0) + p.max(0)) / 2
    m = np.array([[k, 0, WIDTH / 2 - k * middle[0]], [0, k, HEIGHT / 2 - k * middle[1]]])
    size = (WIDTH, HEIGHT)
    color = cv2.warpAffine(im, m, size, flags=cv2.INTER_AREA, borderMode=cv2.BORDER_REPLICATE)
    alpha = cv2.GaussianBlur(cv2.warpAffine(solid, m, size), (0, 0), 0.9)
    alpha[[0, -1]] = 0
    alpha[:, [0, -1]] = 0
    out.append(np.dstack([color[..., ::-1], (alpha * 255).astype(np.uint8)]).tobytes())
    q = p * k + m[:, 2]
    out.append(q.astype("<f4").tobytes())
    print(name, "copies", len(seen), "spread %.1f %% of a palm" % (spread / palm * 100))
open("hands.bin", "wb").write(b"".join(out))
