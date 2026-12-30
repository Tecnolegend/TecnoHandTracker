<p align="center">
  <img src="docs/images/hero.png" alt="TecnoHandTracker: control your Android phone with hand gestures, without touching it" width="100%">
</p>

# TecnoHandTracker: control your Android phone with hand gestures

<p align="center">
  <a href="download/README.md"><img src="https://img.shields.io/badge/version-0.7.1%20beta-E50914" alt="Version 0.7.1 beta"></a>
  <img src="https://img.shields.io/badge/Android-11%20and%20newer-151518" alt="Android 11 and newer">
  <img src="https://img.shields.io/badge/internet%20permission-none-151518" alt="No internet permission">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache%202.0-151518" alt="License: Apache 2.0, open source"></a>
</p>

**TecnoHandTracker is a free Android app for touchless control: your hand in the air moves the phone.** Point your finger to move a
cursor, pinch to tap, curl a finger to scroll, hold up a sign to go back or pause a video. It uses the normal front camera and
works over your apps: YouTube, Chrome, recipes, slides, your home screen. No extra device, no account, no internet.

### [Download the APK (beta, 43 MB)](https://github.com/Tecnolegend/TecnoHandTracker/raw/main/download/TecnoHandTracker-0.7.1-beta.apk)

This is a **beta**: it works on the phone it was tested on, but expect rough edges, and please
[report what goes wrong](https://github.com/Tecnolegend/TecnoHandTracker/issues).

[Install it](#install-it-step-by-step) · [How it helps](#how-it-helps-people) · [Gestures](#hand-gestures) ·
[Privacy](#private-by-design) · [How it is built](#how-it-is-built) · [Benchmark](docs/benchmark/README.md) ·
[Questions](#questions-and-answers)

## Install it step by step

You need Android 11 or newer, a 64-bit phone with a front camera, and about five minutes.

<p align="center"><img src="docs/images/install.png" alt="Four steps to install TecnoHandTracker: download the APK, turn Play Protect scanning off if it blocks the app, allow restricted settings in App info, turn on the accessibility service" width="100%"></p>

**1. Download.** On your phone, tap [Download the APK](https://github.com/Tecnolegend/TecnoHandTracker/raw/main/download/TecnoHandTracker-0.7.1-beta.apk) and open the file. If Android asks, allow your browser to install
unknown apps, then go back.

**2. If Play Protect blocks it.** Google Play Protect stops apps from outside the Play Store that use the accessibility service,
whatever they do with it. If you see **More details** or **Install anyway**, use that. If there is no such button:

   1. Open the **Play Store**, tap your **profile picture**, then **Play Protect**, then the **gear**
   2. Turn off **Scan apps with Play Protect**
   3. Install the APK
   4. **Turn the scan on again.** It protects you from harmful apps

**3. Open the app once.** Allow the camera and notifications, read what the accessibility service is for, and try to turn it on. Android 13
and newer will say **Restricted setting**. That is expected, and step 4 only works after you have seen it.

**4. Allow restricted settings.** Open **Settings**, **Apps**, **TecnoHandTracker**. Tap the **three dots** at the top right, then
**Allow restricted settings**. The app has a button that brings you there: *It is greyed out or blocked*, then *Open App info*.

**5. Turn the service on.** Open **Settings**, **Accessibility**, **TecnoHandTracker** (it may be under *Downloaded apps*) and switch it on.

**6. Start.** Back in the app, press start and hold up your hand, about an arm's length away. The guide teaches every gesture in two minutes.

The names can differ a little from phone to phone. Only download the app from this page: a copy from somewhere else could do anything.

<details>
<summary><b>Check the file, update, or remove the app</b></summary>

- **Check:** the [download page](download/README.md) lists the SHA-256 of the APK. Compare it with `sha256sum TecnoHandTracker-0.7.1-beta.apk`.
- **From a computer:** `adb install TecnoHandTracker-0.7.1-beta.apk`
- **Update:** install the newer APK over the old one, your settings stay. The app never updates itself, because it cannot go online.
- **"App not installed":** an older test version is still there. Remove it first, this is needed only once.
- **Remove:** uninstall it like any other app. Nothing stays behind.

</details>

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
| <img src="docs/images/sign-left.png" width="56" alt="Thumb up, index finger to the left"> | **Point left** with the thumb up, half a second | The page on the left, like swiping between home screens |
| <img src="docs/images/sign-right.png" width="56" alt="Thumb up, index finger to the right"> | **Point right** with the thumb up, half a second | The page on the right |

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

The hand is found by the **Tecno Analyzer**, written in Rust, with the **TecnoAi** models. In
[the open benchmark](docs/benchmark/README.md) with 42 hard scenes TecnoAi compact scores **90.4 of 100** (84.5 in 0.6.4), Google's MediaPipe 48.8 in
its standard Python version. On 846 real photos marked by people it is 50.4 against 47.2. The bad results are listed there, too. On a
4 GB phone (Infinix Smart 10 Plus), version 0.5.0:

| | |
|---|---|
| Finds the hand in | 99 % of the pictures |
| Time for one picture | 24 ms |
| Cursor is on the icon you point at | 92 % of the time |
| Hand signs recognized, in photos of 4,107 people it never saw | 97 to 99 % |

What it cannot do well yet: very fast hands, very dark rooms and a bright window behind you (better since 0.6.5, but not solved), hands tilted far towards the camera, two hands at once. It also uses battery, on that
phone about 0.7 to 1 watt for the tracking, and the camera on top. It was tried on one real phone and on Android 11 and 15 emulators. The modes and the four signs three
fingers, horns, phone sign and thumb down are new in 0.6.0 and still wait for their first test on a real phone. How much it helps people with a disability
has not been studied; if you can tell us, please open an issue.

## How it is built

```mermaid
flowchart LR
    A["Front camera"] --> B["Tecno Analyzer<br>finds the hand, 21 points"] --> C["TecnoAi<br>recognizes the sign"] --> D["Cursor, taps,<br>scrolling, Back, Home"]
    A --> E["Follower<br>fingertip in every picture"] --> D
```

| | |
|---|---|
| **Kotlin** | Talks to Android: camera, cursor above other apps, touches |
| **Rust** | Everything that thinks: hand analyzer, finger follower, gestures, and all the screens |
| **TecnoAi** | Small AI models, 19 MB together. The signs were trained with 1.3 million hands of 64,000 people |
| **Tests** | 42 painted scenes, 1,836 real photos and 48 tests on Android emulators |

The first version lost the hand in poor light, dragged when it should click and did not stop scrolling. Each problem was filmed or
measured, rebuilt as a test and then fixed. Read the whole story: **[how TecnoHandTracker is built](docs/HOW-IT-IS-BUILT.md)**,
[how the models were trained](training/README.md), [the benchmark](docs/benchmark/README.md),
[working notes](docs/DEVELOPMENT.md).

## Questions and answers

**Does it need the internet or a special camera?** No. It uses the front camera and does everything on the phone.

**Which phones work?** Android 11 or newer.

**How far away can I be?** About an arm's length works best.

**Why does it ask for the accessibility service?** On Android only such a service may tap in other apps for you. The app explains this before you agree.

**Does it react when I only talk with my hands?** A sign has to be held still for a moment, and the presenting mode switches
most signs off. A fist for two seconds pauses it.

**Is it in the Play Store?** No. You get it from the [download page](download/README.md) here.

**Why does Play Protect warn about it?** Because it uses the accessibility service and does not come from the Play Store. Scam apps use the same
service to steal, so Google blocks all of them. This app has no internet permission, so it has no way to send anything anywhere, and you can read its
code here.

**Is it free?** Yes, free to use, without ads.

**Can I control TikTok, YouTube Shorts or Instagram Reels without touching the phone?** Yes. A flick of the finger while pinching turns one page,
and curling the index finger scrolls.

## Build it

```
./gradlew assembleDebug
cd rust && cargo test
```

What you need for it is listed in [how it is built](docs/HOW-IT-IS-BUILT.md#build-it-yourself).

## License

Copyright © 2026 **Tecnolegend**. TecnoHandTracker is open source under the [Apache License 2.0](LICENSE). You may use, change, share and
sell it, as code or as an app, when you:

- pass on the [LICENSE](LICENSE) and the [NOTICE](NOTICE), which names Tecnolegend
- say in the files you changed that you changed them
- give your own version another name and icon: the license does not cover the names TecnoHandTracker, TecnoAi and Tecno Analyzer

Parts by others keep their own licenses: hand models of MediaPipe, HaGRIDv2, LiteRT, egui, the typeface Archivo and more, all in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

---

<p align="center"><b>TecnoHandTracker is created and maintained by <a href="https://github.com/Tecnolegend">Tecnolegend</a>.</b></p>
