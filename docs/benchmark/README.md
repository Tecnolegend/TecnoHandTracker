# The benchmark

How good is the **Tecno Analyzer** with its **TecnoAi** models? One score from 0 to 100, tests that are hard enough that nobody
gets 100, and real photos marked by people. Every scene and every version is listed, also the bad results.

**At 25 ms per picture:** TecnoAi compact 90.4 (90.3 in 0.6.5, 84.5 in 0.6.4, 82.2 in 0.6.1), TecnoAi exact 85.6 (84.8), MediaPipe 48.8.

## The score

42 painted scenes in which the true place of every hand point is known, 480x640, at the pace of a camera. While a model is still
busy, new pictures pass it by, as on a phone. So being slow costs points, too.

- **17 scenes of the first version**, unchanged, so old results stay comparable: still, waving, dim, dark, far away, very close,
  skin color behind, flickering lamp, turning hand, nobody there and more
- **12 hard ones:** nearly night, very fast, far and dim, a shaking phone, a bright window behind, somebody else's hand, partly
  covered, at the edge, the lamp goes off and on, everything at once
- **8 hard signs:** far away, in the dark, against a window, with a shaking phone
- **5 tasks:** a simulated person moves the cursor to one target after the other, sees it 0.2 s late, misses a little and
  corrects, as in the pointing tests of ISO 9241-9. A target counts when the cursor stays on it for 0.4 s

| Part of the score | What it measures |
|---|---|
| Precision | How near the points are, judged with ten limits from 1 % to 10 % of a palm. Not found counts as wrong |
| Steadiness | Share of the time the cursor is within 55 pixels (720x1600 screen) of where the finger points |
| Usefulness | Bits per second in the tasks, compared with a cursor that sticks to the finger |
| Reliability | Signs recognized, among all signs and everything that happened without being wanted |

The parts are multiplied and the fourth root is taken, so a weak part cannot hide behind a strong one. There are ten signs and
about 60 targets, so chance plays a part: a difference of less than about 3 points between two models says nothing.

| Model, time per picture | Score | Precision | Steadiness | Usefulness | Reliability | Targets | Seconds each | Bits/s |
|---|---|---|---|---|---|---|---|---|
| TecnoAi compact, 10 ms | **89.1** | 75.4 | 91.7 | 91.4 | 100.0 | 60 of 60 | 1.20 | 2.07 |
| TecnoAi compact, 25 ms | **89.9** | 75.8 | 92.4 | 93.4 | 100.0 | 61 of 61 | 1.18 | 2.12 |
| TecnoAi compact, 40 ms | **84.7** | 75.5 | 83.2 | 90.2 | 90.9 | 59 of 59 | 1.22 | 2.05 |
| TecnoAi exact, 10 ms | **88.3** | 74.6 | 90.5 | 90.0 | 100.0 | 59 of 59 | 1.22 | 2.04 |
| TecnoAi exact, 25 ms | **87.0** | 74.9 | 90.0 | 93.4 | 90.9 | 61 of 61 | 1.18 | 2.12 |
| TecnoAi exact, 40 ms | **86.7** | 74.5 | 83.4 | 91.0 | 100.0 | 58 of 58 | 1.24 | 2.06 |
| MediaPipe, 10 ms | **48.5** | 45.0 | 52.9 | 63.8 | 36.4 | 42 of 46 | 1.71 | 1.45 |
| MediaPipe, 25 ms | **48.5** | 45.0 | 52.9 | 63.8 | 36.4 | 42 of 46 | 1.71 | 1.45 |
| MediaPipe, 40 ms | **44.2** | 44.9 | 52.5 | 59.4 | 27.3 | 40 of 44 | 1.80 | 1.35 |

MediaPipe is the Python version of Google's hand tracker with its standard settings on the processor, as a yardstick. It finds
nothing in most dim scenes. On the phone its GPU version did better, see below.

## Real photos

The painted scenes use few hands. These two public test sets have hundreds, with gloves, tools, blur and folded fingers, and the
true points come from people or from a room full of cameras, not from another model. None of the models was trained by us with
them, but they helped to choose one of three mixes of old and new weights in 0.6.1, and one of five ways to use the second finder in 0.6.5. A point counts if it is within a share of the size of the hand; the score is the average over limits from 1 % to 20 %.

**846 photos marked by people** ([CMU hand keypoints](https://huggingface.co/datasets/Voxel51/hand-keypoints), test part)

| Model | Hand found | Points within 5 % | 10 % | 20 % of the hand | Score, all points | Score, index fingertip |
|---|---|---|---|---|---|---|
| TecnoAi exact | 76.4 % | 33.0 % | 58.3 % | 72.6 % | **50.7** | 49.2 |
| TecnoAi compact | 77.0 % | 33.4 % | 57.5 % | 72.4 % | **50.4** | 49.1 |
| TecnoAi compact 0.6.4 | 76.5 % | 33.2 % | 57.1 % | 71.9 % | **50.1** | 48.6 |
| TecnoAi compact before 0.6.1 | 75.7 % | 31.0 % | 56.5 % | 71.4 % | **49.2** | 46.8 |
| MediaPipe | 73.8 % | 29.1 % | 54.1 % | 69.4 % | **47.2** | 45.3 |

**990 photos measured by many cameras** ([FreiHAND](https://lmb.informatik.uni-freiburg.de/resources/datasets/FreihandDataset.en.html), every fourth of the test part)

| Model | Hand found | Points within 5 % | 10 % | 20 % of the hand | Score, all points | Score, index fingertip |
|---|---|---|---|---|---|---|
| TecnoAi exact | 90.6 % | 33.3 % | 64.2 % | 84.1 % | **56.3** | 59.0 |
| TecnoAi compact | 90.6 % | 32.0 % | 62.9 % | 83.0 % | **55.2** | 57.3 |
| TecnoAi compact 0.6.4 | 89.6 % | 31.9 % | 62.5 % | 82.2 % | **54.7** | 56.9 |
| TecnoAi compact before 0.6.1 | 89.1 % | 31.7 % | 62.4 % | 82.7 % | **54.9** | 57.1 |
| MediaPipe | 88.1 % | 29.9 % | 59.9 % | 80.6 % | **52.9** | 55.8 |

The terms of the photos do not allow selling, so they are neither in this repository nor in the app. Every hand is cut out so that
it fills about half the width of the picture, and shown three times, as a camera would.

## Hard light on real photos

300 real photos of hand signs, darkened with the grain of a phone camera or lit as if a window were behind the hand; each is looked at
for two seconds. Until 0.6.2 the finder always saw the picture as it is. Since 0.6.3 it gets every other look at the whole picture with
brighter shadows (`lifted` in `rust/analyzer/src/lib.rs`), at no cost in time. The strength was chosen with these photos.

| Hand found | 0.6.2 | 0.6.3 | **0.6.5** |
|---|---|---|---|
| Window behind | 153 of 300 | 169 | 266 |
| 3 % of good light | 133 | 138 | 258 |
| 1.5 % of good light | 46 | 48 | 223 |
| Something else taken for a hand (2,400 pictures of faces and rooms) | 141 | 134 | 134 |

Since 0.6.5 a second finder, trained for poor light (`training/README.md`), takes that other look. More hands also mean a few more signs that
are in none of these pictures: 12, 4 and 9 of 300 (4, 3 and 1 in 0.6.4), in the order of the table. The photos of the two public sets, treated the same way, each seen three times:

| Hand found, TecnoAi compact | 0.6.4 | **0.6.5** |
|---|---|---|
| CMU, 3 % of good light | 34.3 % | 58.0 % |
| CMU, window behind | 46.8 % | 55.6 % |
| FreiHAND, 3 % of good light | 25.9 % | 70.0 % |
| FreiHAND, window behind | 48.0 % | 69.6 % |

## On the phone

All 42 scenes on the phone, version 0.7.1:

| Model | Score | Precision | Steadiness | Usefulness | Reliability | Targets | Bits/s | ms |
|---|---|---|---|---|---|---|---|---|
| TecnoAi compact | **90.5** | 76 | 92 | 96 | 100 | 62 of 62 | 2.17 | 23.5 (48.6) |
| TecnoAi exact | **86.7** | 75 | 84 | 91 | 100 | 59 of 59 | 2.05 | 42.5 (84.3) |

The computer gives compact 89.9 at 25 ms and exact 86.5 at 40 ms, so the numbers from the computer hold for this phone.

These are results of the 17 scenes of the first version, to compare with older versions.

| Column | Meaning |
|---|---|
| ms | Time to find the hand in one picture, median (and 95th percentile) |
| Found | Pictures with a hand in which it was found |
| Exact | Pictures in which the fingertip is off by less than 5 % of a palm |
| On icon | As steadiness above |
| Jumps | Sudden moves of the cursor that the finger did not make, 95th percentile |
| Wrong | Hands found where there is none |

Infinix Smart 10 Plus (X6725B), Unisoc T7250, 4 GB, Android 15. One run each, on different days, so a few points up or down mean
nothing. The app takes "TecnoAi compact" on this phone.
Up to version 0.5.0 the app called the TecnoAi models "Rust" and "Rust compact". MediaPipe is no longer in the app since 0.6.0.

| Version | Model | ms | Found | Exact | On icon | Jumps | Wrong |
|---|---|---|---|---|---|---|---|
| 0.7.1 | TecnoAi exact | 42.5 (84.3) | 99.3 % | 92.6 % | 92.5 % | 27 px | 0 |
| | **TecnoAi compact** | 23.5 (48.6) | 99.7 % | 92.9 % | 98.3 % | 15 px | 0 |
| 0.5.0 | TecnoAi exact | 42.4 (86.9) | 97.9 % | 90.6 % | 90.9 % | 29 px | 0 |
| | **TecnoAi compact** | 23.6 (48.8) | 99.0 % | 84.8 % | 92.1 % | 16 px | 0 |
| | MediaPipe GPU | 53.6 (72.9) | 89.4 % | 78.5 % | 79.9 % | 30 px | 0 |
| 0.4.3 (battery 23 %) | TecnoAi exact | 79.4 (173.3) | 97.9 % | 90.5 % | 80.8 % | 33 px | 0 |
| | **TecnoAi compact** | 30.4 (51.2) | 99.0 % | 85.0 % | 93.3 % | 13 px | 0 |
| | MediaPipe GPU | 75.8 (88.8) | 84.6 % | 73.9 % | 75.1 % | 29 px | 1 |
| 0.4.2 | TecnoAi exact | 46.7 | | | 85.6 % | | |
| | **TecnoAi compact** | 25.4 (54.0) | 99.1 % | 85.5 % | 93.9 % | 17 px | 1 |
| | MediaPipe GPU | 56.0 | | | 76.6 % | | |
| 0.4.1 | TecnoAi exact | 42.6 | | | 90.6 % | | |
| | **TecnoAi compact** | 23.6 (48.5) | 99.0 % | 84.9 % | 92.3 % | 15 px | 0 |
| | MediaPipe GPU | 49.4 | | | 80.9 % | | |
| 0.4.0 | TecnoAi exact | 46.1 (93.7) | 97.7 % | 91.8 % | 90.2 % | 30 px | 0 |
| | **TecnoAi compact** | 25.2 (51.7) | 99.0 % | 85.0 % | 85.4 % | 14 px | 0 |
| | MediaPipe GPU | 60.4 (73.7) | 87.3 % | 76.9 % | 78.9 % | 41 px | 1 |

Empty cells were not written down. Both gestures were recognized and no false action happened in every run that lists them.

At the pace of a camera, without the camera itself:

| Version | Model | Pictures per second | Processor, share of one core | Power, idle and running |
|---|---|---|---|---|
| 0.7.1 | TecnoAi compact | 26.8 | 120 % | 1277, 2841 mW |
| 0.4.3 | TecnoAi compact | 29.3 | 161 % | 1378, 2118 mW |
| 0.4.2 | TecnoAi compact | 28.3 | 125 % | 1860, 2568 mW |
| 0.4.1 | TecnoAi compact | 29.6 | 126 % | 821, 1822 mW |
| 0.4.0 | TecnoAi exact | 21.2 | 172 % | 965, 3057 mW |

Goal: under 10 ms per picture. Not reached. The time from camera to cursor was not measured; one camera picture alone takes
33 ms.

## On a computer, scene by scene

Every model gets the same fixed time, so these numbers do not depend on the computer and are the same in every run. The first 17
scenes together:

| Model, time per picture | Found | Exact | On icon | Jumps | Wrong hands | Gestures | False actions |
|---|---|---|---|---|---|---|---|
| TecnoAi compact, 10 ms | 99.7 % | 92.9 % | 98.1 % | 12 px | 0 | 2 of 2 | 0 |
| TecnoAi compact, 25 ms | 99.7 % | 92.6 % | 98.3 % | 13 px | 0 | 2 of 2 | 0 |
| TecnoAi compact, 40 ms | 99.3 % | 92.5 % | 92.8 % | 25 px | 0 | 2 of 2 | 0 |
| TecnoAi exact, 10 ms | 99.7 % | 91.8 % | 98.1 % | 14 px | 0 | 2 of 2 | 0 |
| TecnoAi exact, 25 ms | 99.7 % | 92.4 % | 97.8 % | 14 px | 0 | 2 of 2 | 0 |
| TecnoAi exact, 40 ms | 99.3 % | 92.7 % | 91.7 % | 29 px | 0 | 2 of 2 | 0 |
| MediaPipe, 10 ms | 66.6 % | 60.6 % | 71.6 % | 11 px | 0 | 0 of 2 | 0 |
| MediaPipe, 25 ms | 66.6 % | 60.6 % | 71.6 % | 11 px | 0 | 0 of 2 | 0 |
| MediaPipe, 40 ms | 66.2 % | 58.9 % | 67.9 % | 19 px | 0 | 0 of 2 | 0 |

**Every scene at 25 ms:** found / exact / on icon, in percent. For signs: recognized, and after how long. All raw results are in
[`computer/`](computer).

| Scene | TecnoAi compact | TecnoAi exact | MediaPipe |
|---|---|---|---|
| Held still | 100.0% / 99.2% / 100.0% | 100.0% / 100.0% / 100.0% | 100.0% / 100.0% / 100.0% |
| Slow | 100.0% / 100.0% / 100.0% | 100.0% / 100.0% / 100.0% | 100.0% / 100.0% / 100.0% |
| Waving | 100.0% / 94.1% / 100.0% | 100.0% / 94.1% / 100.0% | 100.0% / 88.3% / 99.0% |
| Fast waving | 98.3% / 72.6% / 84.8% | 98.3% / 70.9% / 82.9% | 97.5% / 67.5% / 74.3% |
| Icon to icon | 100.0% / 99.2% / 99.0% | 100.0% / 95.8% / 98.1% | 100.0% / 97.5% / 99.0% |
| Still, dim | 100.0% / 100.0% / 100.0% | 100.0% / 100.0% / 100.0% | 0.0% / 0.0% / 0.0% |
| Waving, dim | 100.0% / 90.8% / 99.0% | 100.0% / 92.4% / 99.0% | 0.0% / 0.0% / 0.0% |
| Waving, dark | 98.3% / 86.6% / 97.1% | 98.3% / 82.4% / 98.1% | 0.0% / 0.0% / 0.0% |
| Far away | 98.3% / 93.2% / 100.0% | 98.3% / 93.2% / 100.0% | 50.8% / 48.3% / 56.2% |
| Very close | 100.0% / 86.6% / 97.1% | 100.0% / 89.9% / 97.1% | 100.0% / 90.8% / 100.0% |
| Skin color behind | 100.0% / 70.6% / 100.0% | 100.0% / 71.2% / 95.2% | 100.0% / 75.0% / 94.3% |
| Flickering lamp | 100.0% / 97.5% / 100.0% | 100.0% / 96.6% / 100.0% | 100.0% / 93.3% / 100.0% |
| Turning | 100.0% / 99.2% / 100.0% | 100.0% / 99.2% / 100.0% | 100.0% / 98.3% / 100.0% |
| Comes and goes | 100.0% / 98.3% / 100.0% | 100.0% / 100.0% / 100.0% | 100.0% / 100.0% / 100.0% |
| Nobody there | 0.0% / 0.0% / 0.0% | 0.0% / 0.0% / 0.0% | 0.0% / 0.0% / 0.0% |
| Two fingers, dim | yes 1.4 s, 0 wrong | yes 1.4 s, 0 wrong | NO, 0 wrong |
| Thumb up, dim | yes 0.9 s, 0 wrong | yes 0.9 s, 0 wrong | NO, 0 wrong |
| Far and dim | 98.3% / 83.1% / 100.0% | 98.3% / 66.7% / 100.0% | 0.0% / 0.0% / 0.0% |
| Nearly night | 97.5% / 79.0% / 96.2% | 94.9% / 65.3% / 92.4% | 0.0% / 0.0% / 0.0% |
| Very fast | 96.0% / 39.6% / 15.2% | 87.6% / 34.8% / 7.6% | 81.7% / 27.5% / 15.2% |
| Fast and dim | 98.3% / 72.0% / 78.1% | 98.3% / 64.4% / 84.8% | 0.0% / 0.0% / 0.0% |
| Shaking phone | 100.0% / 95.0% / 97.1% | 100.0% / 91.6% / 94.3% | 100.0% / 89.2% / 93.3% |
| Window behind | 98.3% / 98.3% / 100.0% | 98.3% / 98.3% / 100.0% | 0.0% / 0.0% / 0.0% |
| Another hand | 100.0% / 96.6% / 100.0% | 100.0% / 99.2% / 100.0% | 0.0% / 0.0% / 0.0% |
| Partly covered | 100.0% / 88.2% / 83.8% | 100.0% / 87.4% / 89.5% | 96.7% / 87.5% / 81.0% |
| At the edge | 100.0% / 65.5% / 78.1% | 100.0% / 67.2% / 36.2% | 100.0% / 59.2% / 69.5% |
| Lamp off and on | 100.0% / 95.8% / 99.0% | 100.0% / 98.3% / 100.0% | 100.0% / 92.5% / 98.1% |
| Small and quick | 100.0% / 95.0% / 100.0% | 100.0% / 92.4% / 100.0% | 26.7% / 25.8% / 28.6% |
| Everything at once | 98.3% / 65.3% / 81.9% | 98.3% / 58.5% / 72.4% | 0.0% / 0.0% / 0.0% |
| V, far away | yes 1.4 s, 0 wrong | yes 1.4 s, 0 wrong | NO, 0 wrong |
| V, nearly night | yes 1.4 s, 0 wrong | yes 1.4 s, 0 wrong | NO, 0 wrong |
| V, shaking phone | yes 1.4 s, 0 wrong | yes 1.4 s, 0 wrong | yes 1.4 s, 0 wrong |
| Fist, far and dim | yes 2.4 s, 0 wrong | yes 2.4 s, 0 wrong | NO, 0 wrong |
| Fist, window behind | yes 2.4 s, 0 wrong | yes 2.4 s, 0 wrong | NO, 0 wrong |
| Fist, turning | yes 2.4 s, 0 wrong | yes 2.4 s, 0 wrong | yes 2.4 s, 0 wrong |
| Thumb up, far away | yes 0.9 s, 0 wrong | yes 0.9 s, 0 wrong | yes 0.9 s, 0 wrong |
| Thumb up, another hand | yes 0.9 s, 0 wrong | yes 0.9 s, 0 wrong | yes 1.4 s, 0 wrong |
| Tap icons | 13 of 13 targets, 1.11 s each, 0 wrong | 13 of 13 targets, 1.11 s each, 0 wrong | 13 of 13 targets, 1.11 s each, 0 wrong |
| Tap small buttons | 12 of 12 targets, 1.20 s each, 0 wrong | 12 of 12 targets, 1.20 s each, 0 wrong | 11 of 11 targets, 1.31 s each, 0 wrong |
| Tap small buttons, dim | 13 of 13 targets, 1.11 s each, 0 wrong | 13 of 13 targets, 1.11 s each, 0 wrong | 0 of 3 targets, 0 wrong |
| Tap small buttons, far | 10 of 10 targets, 1.44 s each, 0 wrong | 10 of 10 targets, 1.44 s each, 0 wrong | 6 of 7 targets, 2.39 s each, 0 wrong |
| Tap icons, shaking phone | 13 of 13 targets, 1.11 s each, 0 wrong | 13 of 13 targets, 1.11 s each, 0 wrong | 12 of 12 targets, 1.20 s each, 0 wrong |

These tables are version 0.7.2 (0.7.3 gives the same at 25 ms), with the hand models of 0.7.0. At the 24 ms of the phone the score is the same as in 0.7.1 (89.9). At 40 ms it is 84.7 instead of
85.2, and "Very fast" got worse for a calmer cursor on the way.

0.7.0 has the same hand models as 0.6.6. What changed here comes from the cursor logic and the sign network: the exact model reaches more icons, and at 40 ms the
compact model taps once by mistake while the finger is covered (88.3 to the score above).

0.6.6 has the same models as 0.6.5 and a better cursor logic, which MediaPipe's points go through, too. On icon in 0.6.5: exact model,
"Nearly night" 2.9 % and "Everything at once" 53.3 %; compact model, "Partly covered" 69.5 % and "Very fast" 22.9 %, the only
scene that got a little worse.

What to work on, from this table: very fast hands, partly covered hands, hands at the edge, and the exact model in near darkness.

## Hand signs

`training/compare.py`, points of 4,107 people who were not in the training. "Shaken" moves the points as poor light does.

| | Palm | Two fingers | Fist | Thumb up | Thumb down | Phone sign | Horns | Three fingers | Other signs taken for one |
|---|---|---|---|---|---|---|---|---|---|
| Still | 99.5 % | 99.1 % | 97.8 % | 98.2 % | 97.2 % | 97.8 % | 98.6 % | 98.3 % | 0.15 % |
| Shaken by 3 % of a palm | 99.2 % | 99.0 % | 97.6 % | 98.1 % | 96.9 % | 97.7 % | 98.5 % | 98.3 % | 0.15 % |
| Shaken by 6 % of a palm | 97.0 % | 98.6 % | 95.8 % | 97.0 % | 95.4 % | 97.5 % | 98.2 % | 97.9 % | 0.17 % |

**From every side** (since 0.6.2). Hands that were not in the training, turned in space by 25 to 30 degrees; the phone sign at every tilt
from -90 to 90 degrees. Only clear signs were picked, so 100 % is too kind.

| Version | Phone sign, front | side or above | Fist, front | side or above | Palm, side or above | Horns, side or above |
|---|---|---|---|---|---|---|
| before 0.6.2 | 45 % | 39 % | 67 % | 62 % | 59 % | 94 % |
| **0.6.2** | 100 % | 100 % | 100 % | 100 % | 99 % | 100 % |

**The whole way, from a photo to the action** (`rust/bench/examples/signs.rs`), photos of other people, each looked at for two seconds:

| Sign | Photos | Hand found | Right action, before | 0.6.2 | Wrong action |
|---|---|---|---|---|---|
| Phone sign, as photographed | 60 | 60 | 60 | 60 | 0 |
| Phone sign, turned 60 degrees left / right | 60, 60 | 60, 60 | 46, 51 | 59, 60 | 0 |
| Horns | 100 | 99 | 99 | 99 | 0 |
| Three fingers | 100 | 99 | 96 | 98 | 0 |
| Thumb up | 100 | 98 | 97 | 97 | 0 |
| Thumb down | 100 | 95 | 94 | 94 | 0 |

## Low light

Photos of people who were not in the training, darkened with the grain, lamp color and long exposure of a phone camera. How far the
fingertip is off, in percent of a palm, median and 90th percentile, 400 photos each.

| Model | Good light | 8 % of it | 2.5 % of it |
|---|---|---|---|
| TecnoAi compact before 0.6.1 | 1.8, 4.0 | 2.7, 9.0 | 5.7, 28.5 |
| **TecnoAi compact 0.6.1** | 1.5, 3.9 | 2.2, 7.0 | 4.2, 15.8 |

In the darkest pictures it recognized a hand in 358 of 400 before and in 391 now, otherwise in all 400.

**What did not get better:** a sign that nobody made in "Partly covered", none before. On 300 photos of faces, 8 pictures each, it saw a
hand in 141 pictures instead of 117, and the cursor moved in 23 instead of 24; no gesture fired. A V in near darkness and a fist in
front of a window were not recognized until 0.6.5. Scrolling on a recorded video: 7.8 of 8 strokes down and 8 of 8 up, before 7.9
and 8. This benchmark has no scroll test yet, although a wrong model can break exactly that.

## All tests of the app

Version 0.6.0. For 0.6.1, in which only the hand model changed, the tests on the computer and the four Android suites that use the
model (`LandmarkerTest`, `GlideTest`, `TrackingTest`, `BenchmarkTest`) ran again, all passed.

| Tests | Where | Passed |
|---|---|---|
| Gestures, cursor, settings, sequences of recorded hands (`rust/core`) | computer | 104 of 104 |
| Pages and drawing (`rust/ui`) | computer | 20 of 20 |
| Analyzer and benchmark (`rust/analyzer`, `rust/bench`) | computer | 15 of 15 |
| Touches, scrolling, pages, volume, media keys, auto aim (`ControlTest`) | Android 15 emulator | 23 of 23 |
| Hand detection on photos, with both models (`LandmarkerTest`) | Android 15 emulator | 6 of 6 |
| Opening, closing, turning, settings (`LifecycleTest`) | Android 15 emulator | 9 of 9 |
| Smooth cursor and choice of the model (`GlideTest`) | Android 15 emulator | 6 of 6 |
| Tracking service (`TrackingTest`), the benchmark itself (`BenchmarkTest`) | Android 15 emulator | 4 of 4 |

In the first run four of the 48 Android tests did not pass. One was a real fault, fixed before the release: on a slow phone the finger
lifted before the page had stopped. Two were mistakes in tests, and one, a side swipe that ended 27 pixels too far,
did not come back in four more runs. Android 11 was last tested with an older version, Android 17 not yet.

## Repeat it

    scripts/benchmark.sh <libLiteRt.so from the Python package ai-edge-litert 2.4.2> [python with mediapipe] [folder with the photos]
    python training/compare.py hands.npz aspect.npy rust/core/src/shapes.bin 1024,1024,128,48

On the phone: Settings, Benchmark, Start the test. Keep the app open until the bar is full. Unplug the
charger, otherwise the power cannot be measured.

## What it does not show

In the 42 scenes the hands are cut out of four photos and moved by a program. Real rooms, sleeves, rings and unsteady arms are harder. Clicking and
scrolling are checked separately with recorded hand points (`rust/core/tests`).

## A hand that stands still (new in 0.7.0)

`rust/bench/examples/steady.rs`: photos of 160 people who point, each filmed for 3.5 seconds with a hand that sways by 2 pixels and trembles by half a
pixel, light that flickers, and grain. Compact model, 25 ms per picture. Two hands were not found.

| | 0.6.6 | **0.7.0** |
|---|---|---|
| The cursor follows calmly | 115 of 158 | 153 of 158 |
| Stuck, because the thumb on the other fingers counted as the grip for scrolling | 40 | 1 |
| Stands still, most of them with the fingertip outside the picture | 3 | 4 |

Where it follows, half of the people see it tremble by less than 0.7 screen pixels in 95 % of the pictures.

**Resting, as filmed (new in 0.7.1).** Real hands sway more than that: 20 to 45 screen pixels within a second. `rust/bench/examples/feel.rs` repeats this
with a drawn hand, without pictures. The person who aims sees the cursor two pictures late.

| | 0.7.0 | 0.7.1 | **0.7.2** |
|---|---|---|---|
| Hand sways by 25 px a second, cursor moves by | 17.8 px | 2.9 px | 0.9 px |
| Calmest moments of a filmed hand, 25 px, cursor moves by | 14.6 px | 1.6 px | 0.5 px |
| Hand sways twice as much, cursor moves by | | 22.7 px | 5.3 px |
| The finger is found in a wrong place now and then, cursor moves by | | 37.1 px | 1.0 px |
| Cursor behind the hand in the middle of a way of 60 / 150 / 400 px | 31 / 11 / 4 ms | 56 / 12 / 4 ms | 59 / 12 / 4 ms |
| Small targets, bits per second | 2.15 | 2.09 | 2.04 |
| Auto aim, sudden steps of the cursor on a home screen | 39 px | 15 px | 15 px |

The 158 photographed people again, now swaying as much as a filmed hand (`SWAY=2.5`): the resting cursor moves 24 px a second in 0.7.1 and 9 in 0.7.2.
Auto aim between two keys in poor light: the worst second moved the cursor by 101 px in 0.7.2 and by 19 px in 0.7.3, where a neighbor has to stay nearer for a moment. A hand that sways twice as much still moves the cursor visibly at its worst.

**The signs left and right** are a rule. Points of 46,484 photographed hands with thumb and index finger stretched, turned until the index finger points to a side:
96 % known, 93 % if 15 degrees off, 78 % if 25 degrees off. Among 1.27 million hands that show something else, at most 0.08 % of any gesture are taken for one,
except a hand that frames a picture with the other one: it has the same shape.
