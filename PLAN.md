# TecnoHandTracker: Plan

Status: **waiting for approval**. No app code and no repository exist yet.
Checked on 2026-12-23. "Verified" means I read the package, source or official docs. "To prove" means a milestone has to test it.

## 1. Goal

Control the whole phone with one hand through the front camera: a cursor follows the index finger, and gestures tap, long-press, drag, go Back, go Home, open Recents and pause.
Done means you do all of that on your real phone without touching the screen, with measured latency reported.

Not in scope: Play Store release, two-hand gestures, cloud features, reading texts on the screen.

## 2. Findings that shaped the design

| # | Finding | Decision |
|---|---|---|
| 1 | **MediaPipe includes Google telemetry.** `tasks-core` 1.5.0 depends on `transport-backend-cct`, whose manifest adds INTERNET and ACCESS_NETWORK_STATE. `TasksStatsLoggerFactory` always creates the real logger. *(Verified in the bytecode)* | Rewrite that one factory method at build time to return MediaPipe's own `TasksStatsDummyLogger`. Remove both permissions and the transport components from the manifest. The build **fails** if the merged manifest contains INTERNET. |
| 2 | **egui cannot be reopened in the same process.** winit 0.30.13 ignores Android's Destroy event and allows one event loop per process. Start tracking, swipe the app away, reopen it: the UI would fail while the tracking service keeps the process alive. *(Verified in source)* | Run the egui screens in their own process, `:ui`, which ends with the activity. A UI crash also cannot stop tracking. |
| 3 | **egui gets no Android insets** (status bar, notch, navigation bar). winit drops the event. *(Verified in source)* | Kotlin reads the insets and passes them to egui. |
| 4 | **egui's Android keyboard support has open bugs.** | No screen needs typing. Sliders, toggles and pickers only. |
| 5 | **An injected gesture cancels a real touch in progress.** *(Verified, Android docs)* | Suspend injected gestures while you touch the screen. Detection method to prove in M4. |
| 6 | **The camera service cannot be created from the background.** *(Verified, Android docs)* | Start from the app or the notification. On screen lock, release the camera but keep the service, then reopen the camera on unlock. To prove in M2, especially on Android 14+. |
| 7 | **MediaPipe also depends on `litertlm-android`**, an LLM runtime with a 22 MB arm64 library. Hand tracking does not appear to use it. | Exclude it. Hand tracking must pass on both GPU and CPU without it, otherwise it returns. |
| 8 | **The app cannot know in advance that a tap will open an app.** | Listen only for window-change events, which carry the app's package name, and start the transition then. It may start slightly after Android's own animation. `canRetrieveWindowContent` stays false, and the disclosure screen mentions these events. |

## 3. Architecture

```
MAIN PROCESS                                     :ui PROCESS
 TrackingService (foreground, type camera)        MainActivity (GameActivity)
   CameraX 640x480, latest frame only              libtht_ui.so: egui screens
   MediaPipe Hand Landmarker, GPU then CPU               |
        | 21 landmarks + timestamp                       |
   libtht_core.so (Rust, JNI)                            |
     mapping > One Euro > gesture state machine          |
        | cursor + action                                |
 ControlService (AccessibilityService)                   |
   cursor/transition overlay, dispatchGesture            |
        +------------ private AIDL: settings, status, ---+
                      live landmarks for practice
```

**Rust crates**
- `tht-core`: pure logic with no Android code, so it is fully tested on a normal computer.
- `tht-jni`: thin bridge for the tracking process.
- `tht-ui`: egui screens.

**Hot path.** Kotlin writes landmarks to one preallocated direct buffer, makes one JNI call, and reads the cursor and action from a second one. Our code allocates nothing per frame. MediaPipe's Java API allocates its own result objects, which we cannot avoid.

**Settings.** The main process owns one versioned file, written atomically. The UI changes settings only through AIDL.

**Approaches considered**

| Option | Trade-off |
|---|---|
| **A. egui in its own process (chosen)** | Keeps your stack and avoids finding 2. Costs a small AIDL layer and some memory. |
| B. egui in the same process | Simpler, but reopening the app breaks. |
| C. Jetpack Compose screens, Rust core only | Best keyboard, insets and TalkBack support, but drops egui. This is the fallback to show you if M1 finds a blocker. |

## 4. Gestures

All distances are divided by palm size, so distance from the camera does not matter. Starting values below are tuned on your phone.

| Gesture | Rule |
|---|---|
| Cursor | Index fingertip through the active area, sensitivity, then One Euro. Freezes while another gesture is held. |
| Pinch | Separate close and open thresholds, stable for 2 frames. The cursor locks to its position about 100 ms **before** the pinch, because pinching already moves the fingertip. |
| Tap | Released before 500 ms without moving |
| Long press | Held 500 ms without moving. Stays pressed until release, so icons can be dragged. |
| Drag / scroll | Moves past a small threshold while pinched. Sent as linked `continueStroke` segments. |
| Back | Thumb up, held for 0.5 s. |
| Endless scroll down | Thumb and middle finger together, index finger curls like on a mouse wheel. |
| Endless scroll up | The same with thumb and ring finger. |
| Home / Recents / Pause | Palm 1 s, V 1 s, fist 2 s, with a progress ring. Each fires once and must be released first. |

- **Fist pause:** the cursor hides and the camera continues at a low rate, because it must see the fist that resumes tracking.
- **Notification Pause, or screen off:** the camera is fully off.
- Losing the hand during a drag releases the touch.
- If live drag is not smooth, the fallback is one swipe on release. I will show you measurements before switching.

## 5. Pinned versions

| Component | Version | Note |
|---|---|---|
| minSdk / targetSdk / compileSdk | 30 / 37 / 37 | 37 is the latest stable; 38 is beta |
| Android Gradle Plugin | 9.5.3 | Supports up to API 37 |
| Gradle | 9.6.0 | The version AGP 9.5 documents |
| Kotlin | 2.5.0 | AGP bundles 2.2.10; override to prove in M1 |
| JDK | 21 | Installed; AGP needs 17+ |
| NDK | 28.2.13676358 | AGP 9.5 default |
| Build tools | 36.0.0 | AGP 9.5 default |
| Rust / cargo-ndk | 1.100.1 / 4.1.2 | |
| eframe, egui | 0.38.1 | Uses winit 0.30.13 |
| android-activity | 0.6.2 | |
| GameActivity | **4.4.0** | Not 4.4.2: android-activity supports 4.4.0 |
| jni | 0.22.5 | |
| CameraX | 1.7.0 | |
| MediaPipe tasks-vision | 1.5.0 | Its arm64 library is 16 KB page aligned |
| Hand model | `hand_landmarker` float16 v1, 7.8 MB | Bundled, checksum verified |
| Lifecycle / core-ktx | 2.11.1 / 1.20.0 | |

The full set has not been built together yet. M1 proves it, and any change is recorded in `CLAUDE.md`. Phone builds are arm64-v8a; x86_64 is for emulator tests.

## 6. Performance

| Target | Outlook |
|---|---|
| Inference under 20 ms | Google reports 12.3 ms GPU and 17.1 ms CPU on a Pixel 6. Your phone may differ. |
| 30 fps or more | Likely in good light. In low light the camera may slow down. |
| Camera to cursor under 80 ms | **The tightest target.** One 30 fps camera frame already takes 33 ms, before inference, smoothing and display. |

The HUD shows fps, inference ms and total ms (median and 95th percentile). Total runs from the camera's sensor timestamp to the frame that draws the cursor. It excludes the screen's own delay, so I will also give you a slow-motion video test. Real numbers are reported even when a target is missed.

## 7. Privacy and safety

- No INTERNET permission, analytics or saved frames. Backup is off.
- Accessibility capabilities: perform gestures and window-change events only.
- Ways to stop: notification Stop, the app's Stop button, or Android accessibility settings. Overlays never take touches.
- The app explains "restricted settings" for sideloaded installs (13+).
- Android 17 Advanced Protection reportedly blocks services that are not declared accessibility tools. The source is press coverage, so I will confirm it on an emulator if possible.
- `isAccessibilityTool` stays unset. Google reserves it for apps whose main purpose is helping people with disabilities. A Play release would also need a declaration and a prominent disclosure.

## 8. Toolchain and testing

| Tool | State here |
|---|---|
| JDK 21, Rust 1.97.0, Gradle 8.14.3, gh, git | Present. Rust and Gradle get project-pinned versions. |
| Android SDK, NDK, adb, cargo-ndk, Rust Android targets | **Missing**, installable here |
| Emulator | **Not practical here**: no hardware virtualization (`/dev/kvm`) |
| Your phone | **Not reachable from here** |

- **Here:** Rust tests, Kotlin tests, lint (`NewApi` is an error), APK builds, manifest check.
- **GitHub Actions:** emulator tests on Android 11 (API 30) and Android 17 (API 37). They use your account's Actions minutes, so they run once per milestone rather than on every push.
- **Your phone:** you install the APK and follow numbered steps. The HUD has a "Share report" button that exports numbers only, so no cable is needed.
- Gesture tests start with synthetic landmark sequences. Real ones are added when you record them in a debug build (landmark numbers only, no images).

## 9. Repository

- `gh repo create` is blocked in this environment. I will open a creation form with the name filled in; you confirm **private**. I check through the API that it is private before the first push.
- First commit includes `.claude/settings.json` with commit, PR and session-link attribution off, plus `.gitignore` for keystores, passwords and `local.properties`.
- Git here is set to the author "Claude". For this repo I will use `Tecnolegend` with your GitHub no-reply address.
- Test builds need one stable signing key, or updates will not install over each other. Keys live in GitHub Actions secrets, never in git. You keep the release key backup.

## 10. Milestones

Each one compiles, passes its tests, runs, and then waits for your go-ahead.

| # | Delivers | Passes when |
|---|---|---|
| 1 | Repo, build, Rust and egui skeleton | egui opens on both emulators and your phone. Rotate, background, and swipe away then reopen 10 times without a crash. Insets correct, TalkBack reads the controls. **egui go/no-go.** |
| 2 | Camera, landmarks, HUD | HUD works on your phone, GPU and CPU both measured, telemetry off, no INTERNET. Camera stops on lock and returns on unlock. |
| 3 | Cursor overlay, smoothing | All four corners reachable, cursor steady at rest, real latency reported. |
| 4 | Gestures, system control | State machine tests pass. You open an app, scroll, go Back and go Home by hand. Touch still works. |
| 5 | Theme, transitions, onboarding, guide, calibration, settings | All screens work on both emulators. Reduce motion works. Transitions never block input. |
| 6 | Hardening and release | 30-minute battery and heat run, edge cases tested, signed APK, README. |

## 11. Main risks

| Risk | Response |
|---|---|
| Latency above 80 ms | Tune smoothing, camera frame rate and optional motion prediction. Report the real number. |
| Jerky live drag through `dispatchGesture` | Prototype first in M4. Fallback: swipe on release. |
| egui blocker | Found in M1, before the screens are built. Fallback: option C. |
| GPU failure on some phones | Automatic CPU fallback, shown in the HUD. |
| Manufacturer battery limits kill the service | Detect it, notify you, and give steps for your phone. |
| Accidental gestures | Thresholds tuned on recordings, plus calibration. |
| Heat and battery | Lower rate when no hand is visible, plus battery mode. |

## 12. Changes made while building

- egui draws with OpenGL instead of wgpu, which crashed on the Android 11 emulator.
- MediaPipe's usage statistics are disabled at build time, and its Play and data transport libraries are left out.
- The build fails on any permission that is not on a fixed list.
- Only the four gestures that trigger an action can be remapped. Pinching with the index finger always acts as a finger.
