"""Builds app/src/main/assets/hand_landmarker_light.task from Google's own light hand models.

They come without the metadata that MediaPipe Tasks needs. Input and output are the same as in the
full models, so theirs is copied. Needs ai-edge-litert and flatbuffers.

  python light_detector.py hand_landmarker.task palm_detection_lite.tflite hand_landmark_lite.tflite out.task

The two light models: https://storage.googleapis.com/mediapipe-assets/<name>, Apache License 2.0.
"""
import sys
import zipfile

import flatbuffers
import numpy as np
from ai_edge_litert import schema_py_generated as tflite

NAME = "TFLITE_METADATA"


def metadata(model):
    m = tflite.Model.GetRootAsModel(model, 0)
    for i in range(m.MetadataLength()):
        if m.Metadata(i).Name() == NAME.encode():
            return bytes(m.Buffers(m.Metadata(i).Buffer()).DataAsNumpy())
    raise SystemExit("no metadata")


def with_metadata(model, data):
    m = tflite.ModelT.InitFromObj(tflite.Model.GetRootAsModel(model, 0))
    buffer = tflite.BufferT()
    buffer.data = np.frombuffer(data, np.uint8)
    m.buffers.append(buffer)
    entry = tflite.MetadataT()
    entry.name = NAME
    entry.buffer = len(m.buffers) - 1
    m.metadata = (m.metadata or []) + [entry]
    builder = flatbuffers.Builder(1 << 22)
    builder.Finish(m.Pack(builder), b"TFL3")
    return bytes(builder.Output())


full, palm, hand, out = sys.argv[1:]
with zipfile.ZipFile(full) as source, zipfile.ZipFile(out, "w", zipfile.ZIP_STORED) as target:
    for name, light in ("hand_detector.tflite", palm), ("hand_landmarks_detector.tflite", hand):
        target.writestr(name, with_metadata(open(light, "rb").read(), metadata(source.read(name))))
