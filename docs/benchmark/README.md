# The benchmark

One hard test for everything between the camera and the cursor. The same test runs in the app (Settings, Benchmark) and on a
computer, so anyone can repeat it. Results are never picked: every scene and every version is listed, also the bad ones.

## What is tested

17 painted scenes in which the true place of every hand point is known, 1,980 pictures of 480x640. They play at the pace of a
camera, 30 per second. While a model is still busy, new pictures pass it by, as on a phone; so a slow model also gives a worse
cursor.

- **Cursor:** held still, slow, waving, fast waving, from icon to icon, still in dim light, waving in dim light, waving in the
  dark, far away, very close, skin color behind, flickering lamp, turning hand, comes and goes
- **Gestures:** two fingers and thumb up, both in dim light
- **Nobody there**

| Column | Meaning |
|---|---|
| ms | Time to find the hand in one picture, median (and 95th percentile) |
| Found | Pictures with a hand in which it was found |
| Exact | Pictures in which the fingertip is off by less than 5 % of a palm |
| On icon | Share of the time the cursor is within 55 pixels (720x1600 screen) of where the finger points |
| Jumps | Sudden moves of the cursor that the finger did not make, 95th percentile |
| Wrong | Hands found where there is none |

## On the phone

Infinix Smart 10 Plus (X6725B), Unisoc T7250, 4 GB, Android 15. One run each, on different days, so a few points up or down mean
nothing. The app takes "Rust compact" on this phone.

| Version | Model | ms | Found | Exact | On icon | Jumps | Wrong |
|---|---|---|---|---|---|---|---|
| 0.5.0 | Rust | 42.4 (86.9) | 97.9 % | 90.6 % | 90.9 % | 29 px | 0 |
| | **Rust compact** | 23.6 (48.8) | 99.0 % | 84.8 % | 92.1 % | 16 px | 0 |
| | MediaPipe GPU | 53.6 (72.9) | 89.4 % | 78.5 % | 79.9 % | 30 px | 0 |
| 0.4.3 (battery 23 %) | Rust | 79.4 (173.3) | 97.9 % | 90.5 % | 80.8 % | 33 px | 0 |
| | **Rust compact** | 30.4 (51.2) | 99.0 % | 85.0 % | 93.3 % | 13 px | 0 |
| | MediaPipe GPU | 75.8 (88.8) | 84.6 % | 73.9 % | 75.1 % | 29 px | 1 |
| 0.4.2 | Rust | 46.7 | | | 85.6 % | | |
| | **Rust compact** | 25.4 (54.0) | 99.1 % | 85.5 % | 93.9 % | 17 px | 1 |
| | MediaPipe GPU | 56.0 | | | 76.6 % | | |
| 0.4.1 | Rust | 42.6 | | | 90.6 % | | |
| | **Rust compact** | 23.6 (48.5) | 99.0 % | 84.9 % | 92.3 % | 15 px | 0 |
| | MediaPipe GPU | 49.4 | | | 80.9 % | | |
| 0.4.0 | Rust | 46.1 (93.7) | 97.7 % | 91.8 % | 90.2 % | 30 px | 0 |
| | **Rust compact** | 25.2 (51.7) | 99.0 % | 85.0 % | 85.4 % | 14 px | 0 |
| | MediaPipe GPU | 60.4 (73.7) | 87.3 % | 76.9 % | 78.9 % | 41 px | 1 |

Empty cells were not written down. Both gestures were recognized and no false action happened in every run that lists them.

At the pace of a camera, without the camera itself:

| Version | Model | Pictures per second | Processor, share of one core | Power, idle and running |
|---|---|---|---|---|
| 0.4.3 | Rust compact | 29.3 | 161 % | 1378, 2118 mW |
| 0.4.2 | Rust compact | 28.3 | 125 % | 1860, 2568 mW |
| 0.4.1 | Rust compact | 29.6 | 126 % | 821, 1822 mW |
| 0.4.0 | Rust | 21.2 | 172 % | 965, 3057 mW |

Goal: under 10 ms per picture. Not reached. The time from camera to cursor was not measured; one camera picture alone takes
33 ms.

## On a computer

Every model gets the same fixed time, so these numbers do not depend on the computer and are the same in every run. They show how
exact a model is and what speed is worth.

| Model, time per picture | Found | Exact | On icon | Jumps | Wrong hands | Gestures | False actions |
|---|---|---|---|---|---|---|---|
| compact, 10 ms | 98.2 % | 82.9 % | 95.2 % | 16 px | 0 | 2 of 2 | 0 |
| compact, 25 ms | 98.2 % | 83.4 % | 94.3 % | 15 px | 0 | 2 of 2 | 0 |
| compact, 40 ms | 98.0 % | 83.6 % | 89.1 % | 27 px | 0 | 2 of 2 | 0 |
| exact, 10 ms | 98.2 % | 90.3 % | 96.9 % | 15 px | 0 | 2 of 2 | 0 |
| exact, 25 ms | 98.4 % | 90.6 % | 96.9 % | 16 px | 0 | 2 of 2 | 0 |
| exact, 40 ms | 98.0 % | 91.4 % | 90.6 % | 33 px | 0 | 2 of 2 | 0 |
| mediapipe, 10 ms | 66.6 % | 60.6 % | 71.5 % | 11 px | 0 | 0 of 2 | 0 |
| mediapipe, 25 ms | 66.6 % | 60.6 % | 71.5 % | 11 px | 0 | 0 of 2 | 0 |
| mediapipe, 40 ms | 66.2 % | 58.9 % | 67.8 % | 19 px | 0 | 0 of 2 | 0 |

MediaPipe is its Python version on the processor. It finds nothing in the dim scenes, so it also misses both gestures there.
Its GPU version on the phone is better, see above. All raw results are in [`computer/`](computer).

**Every scene at 25 ms:** found / exact / on icon, in percent. For gestures: recognized, and after how long.

| Scene | compact | exact | mediapipe |
|---|---|---|---|
| Held still | 100.0 / 99.2 / 100.0 | 100.0 / 100.0 / 100.0 | 100.0 / 100.0 / 100.0 |
| Slow | 100.0 / 99.2 / 100.0 | 100.0 / 100.0 / 100.0 | 100.0 / 100.0 / 100.0 |
| Waving | 100.0 / 78.2 / 97.1 | 100.0 / 94.1 / 100.0 | 100.0 / 88.3 / 99.0 |
| Fast waving | 96.6 / 58.0 / 82.9 | 96.6 / 66.4 / 83.8 | 97.5 / 67.5 / 73.3 |
| Icon to icon | 100.0 / 93.3 / 99.0 | 100.0 / 95.8 / 98.1 | 100.0 / 97.5 / 99.0 |
| Still, dim | 100.0 / 99.2 / 100.0 | 100.0 / 100.0 / 100.0 | 0.0 / 0.0 / 0.0 |
| Waving, dim | 100.0 / 82.4 / 98.1 | 100.0 / 92.4 / 98.1 | 0.0 / 0.0 / 0.0 |
| Waving, dark | 78.4 / 45.7 / 65.7 | 82.1 / 62.4 / 84.8 | 0.0 / 0.0 / 0.0 |
| Far away | 97.5 / 72.9 / 100.0 | 97.5 / 90.7 / 100.0 | 50.8 / 48.3 / 56.2 |
| Very close | 100.0 / 80.7 / 86.7 | 100.0 / 89.9 / 97.1 | 100.0 / 90.8 / 100.0 |
| Skin color behind | 100.0 / 59.7 / 95.2 | 100.0 / 71.2 / 97.1 | 100.0 / 75.0 / 94.3 |
| Flickering lamp | 100.0 / 89.9 / 99.0 | 100.0 / 96.6 / 100.0 | 100.0 / 93.3 / 100.0 |
| Turning | 100.0 / 96.6 / 100.0 | 100.0 / 99.2 / 100.0 | 100.0 / 98.3 / 100.0 |
| Comes and goes | 100.0 / 91.4 / 100.0 | 100.0 / 100.0 / 100.0 | 100.0 / 100.0 / 100.0 |
| Nobody there | 0.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 |
| Two fingers, dim | yes 1.4 s, 0 wrong | yes 1.4 s, 0 wrong | NO, 0 wrong |
| Thumb up, dim | yes 0.9 s, 0 wrong | yes 0.9 s, 0 wrong | NO, 0 wrong |

## Hand signs

`training/compare.py`, points of 4,107 people who were not in the training. "Shaken" moves the points as poor light does.

| | Palm | Two fingers | Fist | Thumb up | Thumb down | Phone sign | Horns | Three fingers | Other signs taken for one |
|---|---|---|---|---|---|---|---|---|---|
| Still | 99.4 % | 99.0 % | 97.8 % | 97.8 % | 96.9 % | 97.9 % | 98.4 % | 98.2 % | 0.14 % |
| Shaken by 3 % of a palm | 99.1 % | 98.9 % | 97.4 % | 97.5 % | 96.5 % | 97.9 % | 98.3 % | 98.2 % | 0.13 % |
| Shaken by 6 % of a palm | 96.7 % | 98.3 % | 95.6 % | 96.2 % | 94.9 % | 97.6 % | 98.0 % | 97.5 % | 0.13 % |

## Low light

Photos of people who were not in the training, darkened with the grain, lamp color and long exposure of a phone camera. How far the
fingertip is off, in percent of a palm, median and 90th percentile, 400 photos each.

| Model | Good light | 8 % of it | 2.5 % of it |
|---|---|---|---|
| Rust compact (0.5.0) | 1.8, 4.0 | 2.7, 9.0 | 5.7, 28.5 |

In the darkest pictures it recognized a hand in 358 of 400, otherwise in 396 and 400. A new model for poor light is being
trained.

## All tests of the app

<!-- tests -->

## Repeat it

    scripts/benchmark.sh <libLiteRt.so from the Python package ai-edge-litert 2.4.2>
    python training/compare.py hands.npz aspect.npy rust/core/src/shapes.bin 1024,1024,128,48

On the phone: Settings, Benchmark, Start the test. Keep the app open until the bar is full. Unplug the
charger, otherwise the power cannot be measured.

## What it does not show

The hands are cut out of photos and moved by a program. Real rooms, sleeves, rings and unsteady arms are harder. Clicking and
scrolling are checked separately with recorded hand points (`rust/core/tests`).
