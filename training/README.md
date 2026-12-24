# Hand shape network

`rust/core/src/shapes.bin` holds a network of 3,797 numbers (15 KB). It looks at the 21 hand points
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

Python 3.13 with numpy and torch 2.16.0, about two minutes:

    python extract.py annotations.zip hands.npz
    python sizes.py annotations.zip sizes.json
    python prep.py hands.npz sizes.json aspect.npy
    (cd ../rust && cargo run -p tht-core --example grips) > grips.txt
    python train.py hands.npz aspect.npy ../rust/core/src/shapes.bin 25 grips.txt

## Result

On the points of 4,107 people who were not in the training, with the limit of 0.8 that the
app uses, 98 to 99 % of each shape are recognized, and at most 0.4 % of any other gesture is taken
for one.

250 test photos through the app's own hand model, against the rules used before:

| | rules | network |
|---|---|---|
| fist | 33 of 61 | 56 of 61 |
| thumb up | 40 of 59 | 55 of 59 |
| palm | 64 of 66 | 62 of 66 |
| half open hand taken for a palm | 56 of 64 | 0 of 64 |

One hand takes 0.8 microseconds on the build computer. Not measured on a phone.
