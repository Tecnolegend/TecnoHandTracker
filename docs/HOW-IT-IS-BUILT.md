# How TecnoHandTracker is built

A phone camera sees a hand 30 times per second. TecnoHandTracker turns that into a cursor, taps, scrolling and hand signs, in
every app and without internet. This page shows how. The working notes with every decision are in
[DEVELOPMENT.md](DEVELOPMENT.md).

## From the camera to a tap

```mermaid
flowchart TD
    A["Front camera<br>CameraX, 640x480, 30 pictures per second"] --> B["Clean up<br>grain in dim light, brighter shadows"]
    B --> C["Tecno Analyzer, Rust<br>1. find the hand  2. place 21 points on it"]
    B --> D["Follower, Rust<br>follows the fingertip in every picture"]
    C --> E["TecnoAi sign network<br>palm, fist, V, thumb, horns and more"]
    C --> F["Gestures, Rust<br>pinch, drag, scroll, hold"]
    E --> F
    D --> G["Cursor<br>drawn at the speed of the screen, up to 120 Hz"]
    F --> G
    F --> H["Android accessibility service, Kotlin<br>tap, swipe, Back, Home, media keys"]
```

**Why two trackers?** Finding all 21 points took 24 ms per picture on the 4 GB test phone. The follower only watches the
fingertip and takes about 0.3 ms on a computer, so the cursor does not wait for the slower part.

**Why not simply use a ready library?** The first versions ran on Google's MediaPipe library. On the test phone it was too slow
and lost the hand in poor light. Since 0.3.0 the hand is found by the Tecno Analyzer, written in Rust. It runs MediaPipe's hand
models, partly trained further, through LiteRT, but cuts out, follows and checks the hand in its own way.

## The layers

| Layer | Made with | What it does |
|---|---|---|
| Android | Kotlin 2.5, CameraX 1.7 | Camera, permissions, cursor above other apps, touches, notification |
| Bridge | JNI, one call per picture, shared buffers | Passes pictures and results without making garbage |
| Tecno Analyzer | Rust, LiteRT 2.4.2 | Finds the hand, places 21 points, second look when unsure |
| TecnoAi | Four small models, 19 MB together | Exact points, compact points for slower phones, finding a hand in poor light, hand signs |
| Core | Rust, no Android in it | Follows the finger, smooths, recognizes gestures, keeps settings |
| Screens | Rust, egui on OpenGL | Guide, modes, settings, calibration, benchmark |

About 10,000 lines of Rust, 3,700 of Kotlin, 1,000 of Python for training and measuring, and 3,200 lines of tests.

The screens run in a process of their own, so a problem there cannot stop the tracking. The core knows nothing about Android,
so every gesture can be tested on a computer in seconds.

## How TecnoAi was trained

- **Signs:** 1.3 million hands of 64,000 people from the annotations of the HaGRIDv2 dataset, plus 23,878 hands turned in space, so
  that a sign also counts when it is seen from the side. Tested on 4,107 people it never saw.
- **Hand points in poor light:** the compact model went on learning from 23,878 photos that were darkened, blurred, covered and lit
  from behind.
- All of it ran on a normal computer with 4 cores and no graphics card. The app itself learns nothing on your phone.

The scripts, the numbers and also what did not work are in [training/README.md](../training/README.md). What the models build on is
named in [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md).

## How it is tested

- **Own benchmark:** 42 painted scenes with a known truth, from "hand held still" to "shaking phone at night", and 1,836 real photos.
  [All results, also the bad ones](benchmark/README.md)
- **Gesture tests:** recorded and simulated hands run through the real gesture code
- **Device tests:** 48 tests on Android emulators open the app, tap, drag, scroll, lock the phone and close the app
- **A real phone:** an Infinix Smart 10 Plus, an entry-level phone with 4 GB of memory
- **Build guard:** the build fails if the app ever asks for a permission outside a short list. Internet is not on it

## The way here

| Version | What changed |
|---|---|
| 0.1 | Camera, cursor, pinch and scroll. First lessons: clicks turned into drags, scrolling did not stop |
| 0.1.8 | Auto aim, and a first small network for hand signs instead of fixed rules |
| 0.2 | The fingertip is followed in every camera picture |
| 0.3 | The Tecno Analyzer in Rust replaces the ready-made hand tracker |
| 0.4 | The benchmark. A cursor that moved without a finger, stuck drags and false hands were measured and fixed |
| 0.5 | New look for every screen |
| 0.6 | Modes for cooking, videos and slides, four more signs, better sight in the dark, signs from every side |
| 0.6.4 beta | First public release |
| 0.6.5 beta | A second finder, trained for the dark and for windows behind the hand |
| 0.6.6 beta | A cursor that no longer stops while pointing or stays off after a hidden finger |
| 0.7.0 beta | A cursor that stays calm when the thumb rests on the other fingers, and signs for the page on the left and right |
| 0.7.1 beta | A cursor that rests while the hand sways, auto aim that no longer tugs on the way, and a slider for the delay |
| 0.7.2 beta | A resting cursor three times calmer, single wrong pictures passed over, straighter ways, auto aim that holds on at rest |
| 0.7.3 beta | The app opens again right after closing it, and auto aim no longer changes between two keys in poor light |

## Build it yourself

You need JDK 21, the Android SDK (platform 37, build tools 36.0.0), NDK 28.2.13676358, [Rust](https://rustup.rs) and cargo-ndk 4.1.2.

```
git clone https://github.com/Tecnolegend/TecnoHandTracker
cd TecnoHandTracker
cargo install cargo-ndk --version 4.1.2 --locked
./gradlew assembleDebug          # app/build/outputs/apk/debug/app-debug.apk
cd rust && cargo test            # every gesture test, no phone needed
```

`./gradlew assembleRelease` signs the APK if there is a `keystore.properties` with `storeFile`, `storePassword`, `keyAlias` and
`keyPassword`. That file and the key never belong in the repository. After changing a dependency, run `python3 scripts/notices.py`.

---

TecnoHandTracker is created and maintained by [Tecnolegend](https://github.com/Tecnolegend).
