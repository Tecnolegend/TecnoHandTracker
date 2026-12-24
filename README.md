<p align="center">
  <img src="docs/images/hero.png" alt="TecnoHandTracker: control your Android phone with hand gestures, without touching it" width="100%">
</p>

# TecnoHandTracker: hands-free Android control with hand gestures

**TecnoHandTracker lets you control a whole Android phone with your hand in the air.** Point your finger to move a cursor, pinch
to tap, curl a finger to scroll, hold up a sign to go back or pause a video. It uses the normal front camera and works
over your apps: YouTube, Chrome, recipes, slides, your home screen. No extra device, no account, no internet.

[How it helps](#how-it-helps-people) · [Gestures](#hand-gestures) · [Privacy](#private-by-design) ·
[Benchmark](docs/benchmark/README.md) · [Questions](#questions-and-answers) · [Build it](#build-it)

## How it helps people

<table>
<tr>
<td width="50%"><img src="docs/images/use-cooking.png" alt="A recipe on a phone. Two fingers turn the page down, three fingers turn it up"></td>
<td><h3>Cook with wet or messy hands</h3>Flour on your fingers, recipe on the phone. Hold up two fingers and the page moves on. No washing, no
wiping the screen. The same helps when you repair a bike, paint a wall or work in the garden.</td>
</tr>
<tr>
<td><img src="docs/images/use-video.png" alt="A video on a phone. Three fingers play or pause, the horns sign makes it louder"></td>
<td><h3>Watch and listen from a distance</h3>The phone stands on the table and you sit back, eat or fold the laundry. Pause, skip to the next song and change the volume
without getting up.</td>
</tr>
<tr>
<td><img src="docs/images/use-slides.png" alt="A slide on a phone. Two fingers go to the next slide, three fingers go back"></td>
<td><h3>Teach and present</h3>Go through slides or photos while you stand beside the phone. In this mode only the slides react, so you can talk with
your hands.</td>
</tr>
<tr>
<td><img src="docs/images/use-everyday.png" alt="The home screen with a cursor on an app. Thumb up goes back, an open palm goes home"></td>
<td><h3>When touching is hard</h3>For days when a small screen is hard to hit, a finger is hurt or the phone sits in a holder: move a large cursor and pinch. Auto
aim can pull it to the nearest button. You need one hand that you can hold up and move.</td>
</tr>
</table>

Each of these is a **mode**: one tap sets all the signs for it. You can change every sign to your taste.

## Hand gestures

| | Gesture | What it does |
|---|---|---|
| <img src="docs/images/sign-point.png" width="56" alt="Pointing hand"> | **Point** with the index finger | Moves the cursor |
| <img src="docs/images/sign-pinch.png" width="56" alt="Thumb and index finger touch"> | **Pinch** thumb and index finger | Tap. Hold for a long press, hold and move to drag |
| <img src="docs/images/sign-scroll.png" width="56" alt="Curled index finger"> | **Curl** the index finger while the thumb holds the middle or ring finger | Scrolls down (middle finger) or up (ring finger) |
| <img src="docs/images/sign-up.png" width="56" alt="Thumb up"> | **Thumb up**, half a second | Back |
| <img src="docs/images/sign-palm.png" width="56" alt="Open palm"> | **Open palm**, 1 second | Home |
| <img src="docs/images/sign-two.png" width="56" alt="Two fingers"> | **Two fingers**, 1 second | Recent apps |
| <img src="docs/images/sign-three.png" width="56" alt="Three fingers"> | **Three fingers**, 0.7 seconds | Play or pause |
| <img src="docs/images/sign-horns.png" width="56" alt="Index and little finger up"> | **Horns**, 0.7 seconds | Louder, goes on while you hold it |
| <img src="docs/images/sign-phone.png" width="56" alt="Thumb and little finger stretched out"> | **Phone sign**, 0.7 seconds | Quieter, goes on while you hold it |
| <img src="docs/images/sign-down.png" width="56" alt="Thumb down"> | **Thumb down**, 0.7 seconds | Notifications |
| <img src="docs/images/sign-fist.png" width="56" alt="Fist"> | **Fist**, 2 seconds | Pauses everything, and starts it again |

These are the signs of the everyday mode. Each held sign can also open quick settings, change tracks, turn pages, swipe to
the next picture, take a screenshot or lock the phone.

<p align="center"><img src="docs/images/screens.png" alt="Four screens of the app: first page, modes, gesture guide and settings" width="100%"></p>

## Private by design

- **It cannot go online.** The app has no internet permission, and the build fails if anyone adds one.
- **Your camera pictures are never saved.** Each one is used at once, on the phone, and then it is gone.
- **It does not read your screen.** Only if you switch on auto aim does it look where buttons are: their place and size, never
  their text. The switch is off at the start.
- **You stay in charge.** The camera is off while the phone is locked. A real finger on the glass always wins. A fist or the
  notification stops it.

## How well it works

The hand is found by our own **Tecno Analyzer**, written in Rust, with the **TecnoAi** models. In
[our open benchmark](docs/benchmark/README.md) with 42 hard scenes TecnoAi compact scores **81.0 of 100**, Google's MediaPipe 48.6 in
its standard Python version. On 846 real photos marked by people it is 49.2 against 47.2. The bad results are listed there, too. On a
4 GB phone (Infinix Smart 10 Plus), version 0.5.0:

| | |
|---|---|
| Finds the hand in | 99 % of the pictures |
| Time for one picture | 24 ms |
| Cursor is on the icon you point at | 92 % of the time |
| Hand signs recognized, in photos of 4,107 people it never saw | 97 to 99 % |

What it cannot do well yet: very dark rooms, very fast hands, a bright window behind you, hands tilted far towards the camera, two hands at once. It also uses battery, on that
phone about 0.7 to 1 watt for the tracking, and the camera on top. It was tried on one real phone and on Android 11 and 15 emulators. The modes and the four signs three
fingers, horns, phone sign and thumb down are new in 0.6.0 and still wait for their first test on a real phone. How much it helps people with a disability
has not been studied; if you can tell us, please open an issue.

## Questions and answers

**Does it need the internet or a special camera?** No. It uses the front camera and does everything on the phone.

**Which phones work?** Android 11 or newer.

**How far away can I be?** About an arm's length works best.

**Why does it ask for the accessibility service?** On Android only such a service may tap in other apps for you. The app explains this before you agree.

**Does it react when I only talk with my hands?** A sign has to be held still for a moment, and the presenting mode switches
most signs off. A fist for two seconds pauses it.

**Is it in the Play Store?** No. You can build it yourself, see below.

## Build it

```
./gradlew assembleDebug        # versions of the SDK, NDK, Rust and cargo-ndk: see CLAUDE.md
cd rust && cargo test
```

Kotlin talks to Android (camera, cursor, touches). Rust does the hand tracking, gestures and screens. Learn more:
[how it is built and why](CLAUDE.md), [how the models were trained](training/README.md),
[benchmark](docs/benchmark/README.md).

## Thanks

The hand points of TecnoAi build on the hand models of [MediaPipe](https://ai.google.dev/edge/mediapipe) (Apache 2.0). Its signs
were trained with changed annotations of
[HaGRIDv2](https://github.com/hukenovs/hagrid) by Alexander Kapitanov and others, under a variant of CC BY-SA 4.0. Typeface
[Archivo](https://github.com/Omnibus-Type/Archivo), SIL Open Font License 1.1.
