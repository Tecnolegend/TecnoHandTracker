"""MediaPipe in the same benchmark: python with_mediapipe.py run-binary hand_landmarker.task [slower]"""

import struct
import subprocess
import sys
import time

import mediapipe as mp
import numpy as np
from mediapipe.tasks.python import BaseOptions, vision

W, H = 480, 640
bench = subprocess.Popen([sys.argv[1], "pipe", *sys.argv[3:]], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
model = None
cpu = looks = 0
while head := bench.stdout.read(8):
    (at,) = struct.unpack("<d", head)
    if at == 0:
        model = vision.HandLandmarker.create_from_options(vision.HandLandmarkerOptions(
            base_options=BaseOptions(model_asset_path=sys.argv[2]), num_hands=1, running_mode=vision.RunningMode.VIDEO))
        continue
    rgb = np.ascontiguousarray(np.frombuffer(bench.stdout.read(W * H * 4), np.uint8).reshape(H, W, 4)[..., :3])
    start, busy = time.perf_counter(), time.process_time()
    found = model.detect_for_video(mp.Image(image_format=mp.ImageFormat.SRGB, data=rgb), round(at * 1000))
    took = time.perf_counter() - start
    cpu += time.process_time() - busy
    looks += 1
    out = [took, 0.0] + [0.0] * 105
    if found.hand_landmarks:
        out[1] = 1.0
        out[2:44] = [v for p in found.hand_landmarks[0] for v in (p.x, p.y)]
        out[44:] = [v for p in found.hand_world_landmarks[0] for v in (p.x, p.y, p.z)]
    bench.stdin.write(struct.pack("<107f", *out))
    bench.stdin.flush()
print("processor time per picture %.1f ms" % (cpu / looks * 1000), file=sys.stderr)
