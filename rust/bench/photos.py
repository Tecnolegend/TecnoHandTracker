"""The photo test: real photos on which people or a room full of cameras marked the points of the hand. No model
was asked, and none of ours was trained with them. Scored like in papers about hands.

    python photos.py <folder> <photos binary> <libLiteRt.so> <hand_landmarker.task> [points.tflite ...]

The folder has  cmu/   the 846 test photos of "Hand Keypoint Detection in Single Images using Multiview
                       Bootstrapping", from huggingface.co/datasets/Voxel51/hand-keypoints
and             frei/  FreiHAND_pub_v2_eval, unpacked.
Their terms allow research, not selling, so the photos are neither in this repository nor in the app.
Python with mediapipe and opencv.
"""

import json
import pathlib
import subprocess
import sys

import cv2
import numpy as np

W, H = 480, 640
LIMITS = np.linspace(0, 0.2, 21)[1:]
folder, binary, library, task, *models = sys.argv[1:]
folder = pathlib.Path(folder)


def cmu():
    for s in json.loads((folder / "cmu/samples.json").read_text())["samples"]:
        hand = s.get("right_hand") or s["left_hand"]
        im = cv2.imread(str(folder / "cmu" / pathlib.Path(s["filepath"]).name))
        yield im, np.array(hand["keypoints"][0]["points"], float) * [im.shape[1], im.shape[0]], 2.4


def frei():
    root = next(folder.glob("frei/**/evaluation_xyz.json")).parent
    space = json.loads((root / "evaluation_xyz.json").read_text())
    lens = json.loads((root / "evaluation_K.json").read_text())
    for i in range(0, len(space), 4):  # 990 of 3960
        p = np.array(space[i]) @ np.array(lens[i]).T
        yield cv2.imread(str(root / f"evaluation/rgb/{i:08d}.jpg")), p[:, :2] / p[:, 2:], 2.0


def prepare(photos, out):
    """Every photo becomes a camera picture. The hand is somewhere near the middle, as in front of a phone."""
    random = np.random.default_rng(1)
    truth = []
    with open(out, "wb") as f:
        for im, p, room in photos:
            low, high = p.min(0), p.max(0)
            scale = W / ((high - low).max() * room)
            middle = (low + high) / 2 + random.uniform(-0.15, 0.15, 2) * (high - low).max()
            m = np.float32([[scale, 0, W / 2 - middle[0] * scale], [0, scale, H / 2 - middle[1] * scale]])
            how = cv2.INTER_AREA if scale < 1 else cv2.INTER_LINEAR
            f.write(cv2.cvtColor(cv2.warpAffine(im, m, (W, H), flags=how), cv2.COLOR_BGR2RGBA).tobytes())
            truth.append(p * scale + m[:, 2])
    return np.array(truth)


def ours(model, pictures):
    return subprocess.Popen([binary, library, task, model, pictures], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)


def mediapipe(pictures):
    import mediapipe as mp
    from mediapipe.tasks.python import BaseOptions, vision
    model = vision.HandLandmarker.create_from_options(
        vision.HandLandmarkerOptions(base_options=BaseOptions(model_asset_path=task), num_hands=1))
    out = []
    for picture in np.memmap(pictures, np.uint8, "r").reshape(-1, H, W, 4):
        found = model.detect(mp.Image(image_format=mp.ImageFormat.SRGB, data=np.ascontiguousarray(picture[..., :3])))
        out.append([[p.x * W, p.y * H] for p in found.hand_landmarks[0]] if found.hand_landmarks else np.full((21, 2), 1e9))
    return np.array(out)


def score(name, seen, truth):
    size = (truth.max(1) - truth.min(1)).max(1)
    off = np.linalg.norm(seen - truth, axis=2) / size[:, None]
    there = np.median(off, axis=1) < 0.3
    curve = np.mean([(off < l).mean() for l in LIMITS]) * 100
    tip = np.mean([(off[:, 8] < l).mean() for l in LIMITS]) * 100
    within = [f"{(off < l).mean() * 100:.1f} %" for l in (0.05, 0.1, 0.2)]
    print(f"| {name} | {there.mean() * 100:.1f} % | {' | '.join(within)} | **{curve:.1f}** | {tip:.1f} |", flush=True)


for title, photos in (("846 photos marked by people", cmu), ("990 photos measured by many cameras", frei)):
    pictures = str(folder / f"{photos.__name__}.rgba")
    truth = prepare(photos(), pictures)
    print(f"\n{title}\n\n| Model | Hand found | Points within 5 % | 10 % | 20 % of the hand | Score, all points | Score, index fingertip |\n|" + "---|" * 7)
    runs = [("TecnoAi exact", ours("-", pictures))]
    runs += [(pathlib.Path(m).stem.replace("hand_points_", "TecnoAi "), ours(m, pictures)) for m in models]
    for name, run in runs:
        lines = run.communicate()[0].splitlines()
        assert len(lines) == len(truth), name
        score(name, np.array([np.array(l.split(), float).reshape(21, 2) if l else np.full((21, 2), 1e9) for l in lines]), truth)
    score("MediaPipe", mediapipe(pictures), truth)
    pathlib.Path(pictures).unlink()
