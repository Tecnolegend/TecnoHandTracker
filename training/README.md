# Hand shape network

`rust/core/src/shapes.bin` holds a network of 302,437 numbers (1.2 MB). It looks at the 21 hand points
and says whether they show a palm, a V, a fist, a thumb up, or none of these. It is trained on a
computer, once. The app learns nothing on the phone and sends nothing anywhere.

## Data

[HaGRIDv2](https://github.com/hukenovs/hagrid) by Alexander Kapitanov, Andrey Makhlyarchuk, Karina
Kvanchiani, Aleksandr Nagaev and others, under a
[variant of CC BY-SA 4.0](https://github.com/hukenovs/hagrid/blob/master/license/en_us.pdf).
Only the annotations are used (719 MB): 1.3 million hands of 64,000 people. The app has to credit
the data. Check the share-alike terms before publishing the app.

Changed: the points were stretched to the shape of the picture, turned a little, mirrored and
shaken. The annotations do not say what shape a picture has. `prep.py` estimates it for each person
from the proportions of the palm; on 292 pictures with a known shape it was right for 88 %.

The data has none of the grips that click and scroll in this app. The example `grips` prints
them from `pose.rs`, and they count as "none of these".

## Steps

Python 3.13 with numpy and torch 2.16.0, about seven minutes:

    python extract.py annotations.zip hands.npz
    python sizes.py annotations.zip sizes.json
    python prep.py hands.npz sizes.json aspect.npy
    (cd ../rust && cargo run -p tht-core --example grips) > grips.txt
    python train.py hands.npz aspect.npy ../rust/core/src/shapes.bin 45 grips.txt 512,384,192,48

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

## Light hand detector

`light_detector.py` builds `hand_landmarker_light.task` for phones on which the full one is too slow.
On the build computer it takes 5.3 ms instead of 9.2 ms per picture. On 60 photos the finger tip
is off by 3.2 % of a palm length (median) compared to the full one.
