# Hand shape network

`rust/core/src/shapes.bin` holds a network of 1,231,465 numbers (4.9 MB). It looks at the 21 hand points
and says whether they show a palm, a V, a fist, a thumb up, a thumb down, the phone sign (HaGRID: call), horns (rock), three fingers,
or none of these. It is trained on a
computer, once. The app learns nothing on the phone and sends nothing anywhere.

## Data

[HaGRIDv2](https://github.com/hukenovs/hagrid) by Alexander Kapitanov, Andrey Makhlyarchuk, Karina
Kvanchiani, Aleksandr Nagaev and others, under a
[variant of CC BY-SA 4.0](https://github.com/hukenovs/hagrid/blob/master/license/en_us.pdf).
Only the annotations are used (719 MB): 1.3 million hands of 64,000 people. The app has to credit
the data. See `THIRD_PARTY_NOTICES.md`.

Changed: the points were stretched to the shape of the picture, turned a little, mirrored and
shaken. The annotations do not say what shape a picture has. `prep.py` estimates it for each person
from the proportions of the palm; on 292 pictures with a known shape it was right for 88 %.

The data has none of the grips that click and scroll in this app. The example `grips` prints
them from `pose.rs`, and they count as "none of these".

## Steps

Python 3.13 with numpy and torch 2.16.0, about ten minutes:

    python extract.py annotations.zip hands.npz
    python sizes.py annotations.zip sizes.json
    python prep.py hands.npz sizes.json aspect.npy
    (cd ../rust && cargo run -p tht-core --example grips) > grips.txt
    python train.py hands.npz aspect.npy ../rust/core/src/shapes.bin 16 grips.txt 1024,1024,128,48 own.npz

## Result

On the points of 4,107 people who were not in the training. "Noise" shakes the points, as poor light
does, in palm lengths. 0.1.9 used 123,237 numbers and a limit of 0.8. The network is now larger, trained
with much more shaking, and has to be surer (0.88), so that it takes no more other gestures for one.

| | 0.1.9 | now |
|---|---|---|
| no noise: palm, V, fist, thumb up | 99.6, 99.1, 98.4, 98.5 % | 99.5, 99.0, 97.8, 98.2 % |
| noise 0.03 | 98.8, 98.9, 97.8, 98.0 % | 99.2, 99.0, 97.7, 98.0 % |
| noise 0.06 | 87.4, 97.9, 94.9, 96.1 % | 97.2, 98.4, 96.2, 96.8 % |
| other gestures taken for one | 0.11 % | 0.12 % |

So it is better when the points shake and about the same when they do not.

250 test photos through the app's own hand model, against the rules used before 0.1.8:

| | rules | network, limit 0.88 |
|---|---|---|
| fist | 33 of 61 | 56 of 61 |
| thumb up | 40 of 59 | 56 of 59 |
| palm | 64 of 66 | 62 of 66 |
| half open hand taken for a palm | 56 of 64 | 0 of 64 |

Since 0.4.0 it is also trained with the points of 23 photos of the test hand, each turned, blurred and darkened many times
(`own.npz` with the points P, the shape Y and the photo K; an eighth argument leaves photos out). Before, a thumb up with
a bent hand was never recognized and a straight one in 75 %; now 98 and 100 %. A network that had not seen the straight one
got it right in 100 %. `compare.py` on the people who were not in the training, limit 0.88:

| | 1.2 MB, before | 1.2 MB, own hand | 4.9 MB, own hand |
|---|---|---|---|
| no noise: palm, V, fist, thumb up | 99.5, 99.0, 97.8, 98.2 % | 99.5, 99.1, 97.6, 97.9 % | 99.5, 99.0, 98.0, 97.9 % |
| noise 0.06 | 97.0, 98.4, 95.9, 96.9 % | 96.8, 98.4, 95.6, 96.0 % | 97.0, 98.4, 96.4, 96.1 % |
| other gestures taken for one | 0.12 % | 0.11 % | 0.12 % |

The larger network is hardly better. It takes 0.08 ms on the build computer.

0.6.0 added four signs, trained in 16 rounds. The old four stayed as good; all numbers are in `docs/benchmark/README.md`.

0.7.0: 12 rounds more of `viewpoints/train.py` with 35 photos of one more hand (`own.npz`: points of both hand models, signs with few photos
count less). All signs within 0.4 points of before on people it never saw. The signs left and right are a rule, not part of the network.

### Signs from every side (0.6.2)

The phone sign was only recognized at the tilt most people in the photos have. `viewpoints/label.py` names the signs of 23,878 hands
in space (their points come from the exact hand model), `viewpoints/train.py` goes on training the network for 14 rounds with these
hands turned in space and with all tilts of the phone sign, `viewpoints/false.py` tests on every fifth hand, which was kept out:

| Recognized | 0.6.1, front | side or above | 0.6.2, front | side or above |
|---|---|---|---|---|
| phone sign, tilted -90 to 90 degrees | 45 % | 39 % | 100 % | 100 % |
| fist, tilted -30 to 30 | 67 % | 62 % | 100 % | 100 % |
| palm | 100 % | 59 % | 100 % | 99 % |
| horns, three fingers, V | 100 % | 94, 97, 97 % | 100 % | 100 % |

These hands were picked because the old network knew them at their usual tilt, so unclear ones are missing: 100 % is too kind. Hands that
show nothing are taken for a phone sign in 0.12 % of the views (0 before). `compare.py`, 4,107 other people: every sign within 0.4 points
of before, other signs taken for one 0.145 % (0.136). Whole chain on 60 labelled photos, turned by 60 degrees each way
(`rust/bench/examples/signs.rs`): the phone got quieter in 51 and 46 before, 60 and 59 now.

## Compact hand model

    python compact_points.py hand_landmarker.task crops.npy hand_points_compact.tflite
    python refit_points.py hand_landmarker.task hand_points_compact.tflite many_crops.npy

The first makes the 8-bit model, the second trains its last layers again so that the points agree with
the exact model. Without that, touching fingertips seem far apart. The crops used were 1,290 of
MediaPipe's test photos, turned, mirrored and darkened, and 1,263 of the test hand.

### Low light (0.6.1)

`low_light/` has the scripts as they were run, with short names and fixed folders, meant as a record more than a tool. `ds/all.pkl` holds
23,878 photos of hands (HaGRID) with the points the exact model finds on the bright photo, 5,780 pictures without a hand, and
pictures of the test hand. No pictures are in this repository.

1. `convert.py`: the exact model as arrays; the network in `net.py` gives the same numbers
2. `train.py 224 112 big.npz low.npz 1 1e-4`: 7,000 rounds on darkened, blurred, covered and backlit copies, 112 minutes on 4 cores
3. Mix: three quarters old weights, a quarter new. **Do not skip this.** The new weights alone were better in the dark and in the
   painted benchmark, but forgot unusual hands: 45.2 instead of 49.2 on the CMU photos. 25, 50 and 75 % were tried on those photos.
4. `export.py`, `trim.py`: 8 bits, 3.7 MB
5. `correct.py`: the last layer of the points in space again. **Do not skip this either.** Without it touching fingertips measured
   0.78 palm lengths apart and not one scroll worked, which the benchmark does not notice. Check with `replay` and `strokes`.

A smaller model for 160 pixels was trained for four hours and given up: 5.1 % of a palm off in good light instead of 1.8.

## Finding the hand in poor light (0.6.5)

`finder/` has the scripts as they were run. The network that finds the palm (192 pixels, first part of `hand_landmarker.task`) learned to
say about a dark, grainy or backlit copy of a picture what the original says about the bright one, so no labels were needed.
The result is `rust/analyzer/src/dark_finder.tflite`.

1. `get.py`: 50,380 whole photos of people with hands (HaGRID), without the 625 test photos (checked by content; the same people may
   appear in other photos). 600 were kept out to watch the training
2. `train.py`: 20 and 85 minutes on 4 cores. A third of the copies stays bright, a third is dark, a third has a window behind the hand.
   Where the original finds nothing, the network learns to stay quiet
3. `net.py` writes the weights back to the same places of the file, so size and speed stay the same

**It does not replace the original.** Alone it found only 70.3 % of the 846 CMU hands instead of 76.5 %. So the original looks first, and this
one takes the second look at the whole picture, the one with bright shadows. That was the best of five ways, chosen with the
photos and scenes of the benchmark. Other ways: it takes every look but the first (about the same, but in "Everything at once" it settled
on something else than the hand), without bright shadows (a little worse), alone (above).

## Tried and left out

- 0.6.3: 110 minutes more for the compact model, with 24,065 more hands, a fifth of each step tilted up to 50 degrees and stretched, taught
  by the version before. Small buttons far away got more exact (88 % of the pictures, before 79 %), but 304 of 2,400 pictures without
  a hand were taken for one, before 141; half of the change: 196. The score did not get clearly better (82.1 and 84.6, before 84.5).
