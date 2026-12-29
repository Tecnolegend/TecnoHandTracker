# Third-party notices

TecnoHandTracker is made by Tecnolegend. Its own work is under the Apache License 2.0 ([LICENSE](LICENSE), [NOTICE](NOTICE)). It
contains work of others, listed here under their own terms. The authors named here have no part in this app and do not
endorse it. The full license texts are inside the APK (`assets/licenses.txt`) and in this repository at
`app/src/main/assets/licenses.txt`.

## Models and data

| File | Built on | Terms |
|---|---|---|
| `app/src/main/assets/hand_landmarker.task` | Hand models of [MediaPipe](https://github.com/google-ai-edge/mediapipe), Copyright The MediaPipe Authors. Changed only in how the package file starts | Apache License 2.0 |
| `app/src/main/assets/hand_points_compact.tflite` | The same hand model, changed: made smaller (8 bits), then trained further, also with hand photos of HaGRID | Apache License 2.0 for MediaPipe's part. The HaGRID terms below for whatever counts as adapted from HaGRID |
| `rust/analyzer/src/dark_finder.tflite` | The part of the same package that finds the palm, changed: trained further for poor light with hand photos of HaGRID | Apache License 2.0 for MediaPipe's part. The HaGRID terms below for whatever counts as adapted from HaGRID |
| `rust/core/src/shapes.bin` | Trained with annotations of [HaGRIDv2](https://github.com/hukenovs/hagrid), changed: turned, mirrored, stretched and shaken | The HaGRID terms below for whatever counts as adapted from HaGRID |
| `rust/bench/hands.bin`, `app/src/androidTest/assets/*.jpg` | Test photos of MediaPipe, cut out. Not in the APK | Apache License 2.0 |

**HaGRID** and **HaGRIDv2** by Alexander Kapitanov, Karina Kvanchiani, Alexander Nagaev, Roman Kraynov, Andrei Makhliarchuk,
Anton Nuzhdin and others: "Public license with attribution and conditions reserved", a reworked CC BY-SA 4.0,
<https://github.com/hukenovs/hagrid/blob/master/license/en_us.pdf>. The data comes without any warranty. No picture of it is in
this repository or in the app. Whoever passes on the three files named above, changed or not, has to keep this credit and the link, and
whatever counts as adapted from HaGRID stays under that license, also Tecnolegend's part of it.

## Typeface

[Archivo](https://github.com/Omnibus-Type/Archivo) by the Archivo Project Authors, cut down to Latin letters. SIL Open Font
License 1.1, text in `rust/ui/fonts/OFL.txt`.

## Software inside the app

| Software | License |
|---|---|
| [LiteRT](https://github.com/google-ai-edge/LiteRT) 2.4.2 by Google, only its `libLiteRt.so` | Apache License 2.0 |
| AndroidX, CameraX and GameActivity by the Android Open Source Project, Kotlin by JetBrains, Guava and Dagger by Google, JSpecify | Apache License 2.0 |
| [egui](https://github.com/emilk/egui) by Emil Ernerfeldt, winit, glow, jni, serde and the other Rust libraries | MIT, Apache 2.0, BSD, ISC, Zlib, Unicode or Unlicense, listed one by one in `licenses.txt` |
