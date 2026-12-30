# TecnoHandTracker: development notes

Android app: control the phone with hand gestures through the front camera. The short story is in [HOW-IT-IS-BUILT.md](HOW-IT-IS-BUILT.md). These are the working notes: commands, decisions with their reasons, and what was measured.

## Rules
- No INTERNET permission, no analytics, no saved frames. `isAccessibilityTool` stays unset.
- Never commit keystores, passwords, `local.properties`, or photos and videos of people.
- Nothing is called working or fast unless it was run and measured.

## Commands
```
cd rust && cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check
./gradlew lintDebug assembleDebug                                        # phone APK, arm64
./gradlew assembleDebug assembleDebugAndroidTest -Pabis=x86_64           # emulator build
./scripts/emulator-test.sh                                               # needs a running emulator
cargo run -p tht-ui --example svg -- <folder>                            # in rust/: every screen as SVG
```
CI runs on `m*` tags or by hand. Needs JDK 17+, the SDK and NDK listed in `app/build.gradle.kts`, and `cargo-ndk` 4.1.2.
Only some device tests: `./scripts/emulator-test.sh -e class com.tecnolegend.tecnohandtracker.ControlTest`.
Without KVM the emulator needs `ANDROID_I_WANT_MY_TCG=yes` and `-accel off`; one hand detection then takes 20 s.

## Layout
- `rust/core`: gestures, smoothing, mapping, settings format. No Android. Tests with recorded sequences and real photos.
- `rust/jni`: `NativeCore`. Two shared buffers, one call per frame. Layout in `Frame.kt`, must match.
- `rust/ui`: egui screens. Talks to `MainActivity` through `Model` (in) and `Command` (out).
- Main process: `TrackingService` (camera), `ControlService` (cursor, touches), `CoreService` (link to the screens).
- `:ui` process: `MainActivity` and the egui screens only.

## Decisions
- egui runs in the `:ui` process: winit allows one event loop per process and never ends it on Android.
  `MainActivity.terminateNativeCode` does nothing, because GameActivity would wait there for that end and hang. The process ends 10 s after the
  activity (`LINGER`), not at once: Android gives an app that is opened again to the dying process and drops the new screen.
- If Android reopens the app before closing the old one, it lands in the old process and egui would hang.
  `RestartActivity`, in the main process, then opens it in a new one.
- egui draws with OpenGL (`glow`). wgpu crashed on Android 11 ("already connected to another API").
- egui reports safe-area insets but does not apply them, so `App::show` does.
- Accessibility of egui needs two things it does not do itself: the `accesskit_android` feature of
  `accesskit_winit`, and a size on every node (`SizedNodes`). Android hides nodes without a size.
- winit swallows the Back key, so `MainActivity.dispatchKeyEvent` takes it first.
- GameActivity stays at 4.4.0, the version android-activity 0.6.2 supports.
- `check<Variant>Permissions` fails the build on any permission outside its list. Above all, no internet.
- Names: the analyzer (`rust/analyzer`) is the Tecno Analyzer, the models are TecnoAi (exact, compact and the
  signs). The hand point models are MediaPipe's, so its license has to be named wherever the names appear with credits.
- The MediaPipe library left the app in 0.6.0 (it was the fallback). Only LiteRT 2.4.2 stays, for its `libLiteRt.so`.
  MediaPipe for Python is still the yardstick of the benchmark on the computer. There is no fallback if LiteRT does not start.
- Pinching with the index finger always acts as a finger. Thumb and middle finger together turn the index finger
  into a mouse wheel (`scroll.rs`), as filmed: each curl is one stroke with momentum, the way back
  is ignored. Thumb on the middle finger scrolls down, on the ring finger up (0.1.6; one grip for
  both was confusing). On a tilted hand both look equally near, so ring only counts when it is clearly nearer. Back moved to a thumb held up for 0.5 s,
  so that scrolling has that pinch for itself. The four held shapes can be remapped.
- `rust/core/tests/data/wheel_*.txt` are landmarks measured on the two videos. The videos are not in the repo.
- A press is a chain of strokes, 16 to 40 ms long, matching the time between camera pictures. Cancelling starts a tap far outside the screen, because sliding
  away still clicks large controls.
- A real touch blocks hand touches for 600 ms, because `dispatchGesture` cancels the user's finger.
- "Total" delay in the HUD ends when the frame is handed to the display, so the panel adds a little.
- Guide and calibration use practice mode: gestures are reported but do not control the phone.
- Pinches are judged in the image and in space together (MediaPipe world landmarks); finger shapes in space only.
  On photos, touching fingers measure up to 0.15 palm lengths too wide in space.
- A pinch ends when the fingers open by 0.17 palm lengths from their tightest point, not at a fixed distance.
  Released within 0.4 s it is a tap. Both came from the first test on the test phone (0.1.0): clicks became
  drags, and scrolling did not stop.
- The cursor is drawn on every screen refresh (`Glide`), carrying on at its last speed between camera pictures.
  The overlay asks for the fastest refresh rate, except in battery saver.
- While scrolling the cursor stays put and only the virtual finger moves (`Output::touch`). After a long press it carries.
- Letting go while moving is a flick, so apps like Shorts, TikTok and Reels turn exactly one page. They are not
  detected: that needs reading the screen, which only auto aim may do.
- A held shape is judged loosely once recognized, and a fist blocks pinches. The cursor freezes only from 60 % progress.
- The open and close animation stays as it is (since 0.1.1).
- Smoothing is tuned on measured jitter of a still fingertip: about 0.5 px in a 480x640 picture.
- Auto aim: `canRetrieveWindowContent` is there on the condition that auto aim is off by default, uses only the
  position and size of things that can be tapped, never texts, and reads nothing while off. Keep it that way.
- Palm, V, fist and thumb up come from a trained network (5 MB; first 493 KB) (`shapes.rs`, `training/README.md`), the rules in
  `still_shows` only keep a hold going. Pinches and scrolling stay rules: no public data has these grips.
- HaGRIDv2, MediaPipe's models and the rest are credited on the Credits page (button in Settings). Its terms allow sharing and selling, with
  credit, and keep whatever counts as adapted from it under the same kind of license.
- License: Apache 2.0 since 2026-12-29, before "all rights reserved". `LICENSE` is the official text without a change, so GitHub recognizes it;
  the name to pass on is in `NOTICE`. Run `scripts/notices.py` after changing `THIRD_PARTY_NOTICES.md`.
- Look (0.5.0): red means on (the camera sees you, a switch is set, a ring fills). What can be pressed is white or gray. The hand of
  `art.rs` is the picture of every page: dark while the camera is off, on red while it looks for you, a fist while paused.
  Typeface Archivo (`rust/ui/fonts`, SIL Open Font License), cut down to Latin letters; egui's own fonts fill the gaps.
  The live hand card turns red while it recognizes a gesture; auto aim marks four corners, like the calibration page.
- `README.md` is for people who might use the app: use cases first, only measured numbers, limits named. Its pictures (`docs/images`) are
  drawn from the app's own screens (`svg` example). `docs/benchmark` is the official benchmark; repeat it with `scripts/benchmark.sh`.
  Since 0.6.0 it has 42 scenes and a score (precision, steadiness, usefulness, reliability); the first 17 scenes (`BASIC`) never
  change. `rust/bench/photos.py` scores real photos marked by people; they stay out of the repository (terms: no selling).
- Four modes (`Mode` in `settings.rs`: everyday, media, reading, presenting) set the eight held signs at once. The fist pauses in all.
- Rust is always built in release mode; debug egui is too slow to judge.

## Release
1. Raise the version in `rust/Cargo.toml` (then `cargo check`) and `app/build.gradle.kts` (`versionCode` too).
2. `python3 scripts/notices.py` if a dependency changed.
3. All tests, then `./gradlew lintRelease assembleRelease` with `keystore.properties` in place. Always the same key: with another one
   nobody can update.
4. The APK lies in `download/`, which `README.md` and `docs/index.html` link to: replace it with its checksum and change the links. Then tag
   `v<version>` and a GitHub release without files, whose text links to that download. Every version adds 43 MB to the history, so only for real releases. While it is a beta, mark the release as a pre-release.

Test builds (debug) have another signature, so Android wants the old app removed when changing between the two.

## Status
0.7.3-beta: opening the app again, and auto aim in poor light.
- **Restart race** (known since 0.4.2): closed and opened again within a moment, the app sometimes did not come up. The old process killed itself while Android gave
  it the new screen. Now it lives on for 10 s and `RestartActivity` replaces it, waiting until it is really gone. New test `reopeningWorksAtEveryMoment`, 0 to 0.7 s
  after closing: Android logged one dropped screen in 8 with the old code, none with the new one.
- **Auto aim** changed the target because trembling looked like a movement for one picture; the limit at rest never came into play. A neighbor now has to stay
  nearer (`CONVINCED`, distance times seconds). Worst second between two keys in poor light 101 -> 19 px, targets reached as fast as before.
- Android 15 emulator: 49 of 49. "removed with pending start" can still be in the log when the app is opened twice within a second. That is `RestartActivity` replacing
  the old process: the next lines start the screen again, and it comes up.

0.7.2-beta: calmer at rest and on the way. Reported from the phone: 0.7.1 still shakes a little. `feel.rs` got harder resting hands, which showed what was left.
- **Wrong positions.** A resting finger that jumps by more than `JUMP` is believed with the next picture (`Engine::believe`). 37 -> 1 px a second.
- **Swaying.** `SWAY_SHOWS` 5 % instead of 15, `SLACK` 0.05. Whoever sways more gets up to twice the calm: learned after `RESTS_AFTER` of rest (`swaying`).
  Sways twice as much: 23 -> 5 px a second, as filmed 2.9 -> 0.9. `SWAYS` 0.1 was calmer, but swallowed half of a slow 43 px movement (found by a test).
- **On the way** the One Euro filter lets less through across the direction (`ACROSS`): a third less wobble, no delay. 0.1 cost 1.4 points of the benchmark at
  40 ms a picture, 0.3 costs 0.5 and nothing at 25.
- **Auto aim** at rest needs a clearly nearer neighbor (`HAND_OVER_AT_REST`). One change in poor light is left in the test.
- `steady.rs` takes `SWAY=2.5` for real swaying: 158 people, way of the resting cursor 24 -> 9 px a second, 156 calm as before. 2,400 pictures without a raised
  hand: 0 actions. Phone, 0.7.1: compact 90.5 at 23.5 ms, see the benchmark.
- Android 15 emulator: `GlideTest` and `ControlTest` 28 of 29. A side swipe ended 11.5 px too far on the slow emulator (6 allowed), and passed 3 of 3 alone; seen in
  0.6.0 too.

0.7.1-beta: the cursor rests, auto aim is calmer, the delay can be set. Reported from the phone: 0.7.0 shakes less, but still shakes.
- **Why.** `steady.rs` let the hand sway by 2 px of the picture. Filmed hands that rest sway by 20 to 45 px of a 720 px screen within a second, mostly up and
  down, where the screen needs 5.6 px per pixel of the picture (3 sideways). `STILL` held only 9 px.
- **Now** slower than `SWAYS` only 15 % of a movement shows, from `MOVES` on all of it (`Engine::fall_back`). The cursor falls back by at most `SLACK` and catches up
  while the hand moves, never by itself. No waiting, so no delay for real movements. The smoothing slider scales it.
- `rust/bench/examples/feel.rs` measures it without pictures in 30 s: resting, reaching, aiming. Hand 25 px a second: cursor 17.8 -> 2.9 px; calmest moments of a
  film 14.6 -> 1.6 px, worst 33 -> 9. Reaches of 150 px and more as late as before (4 to 12 ms); 60 px: 31 -> 56 ms, and 7 px short. Small targets 3 % slower.
  158 photographed people: way of the resting cursor 19 -> 3 px a second, 153 -> 156 calm. Filmed strokes and signs the same.
- **Auto aim** fades between `PULLS_BELOW` and `FREE_FROM`, and a neighbor has to be nearer, not only the old target left. Sudden steps of the cursor (95 %)
  39 -> 15 px, targets reached within 3 % of before. Against no aim, same hand: 9 % more bits per second on a home screen, 25 % on small buttons, 31 % on keys.
  Scans follow a change after 150 ms at the earliest, not 300. Tried and given up: choosing the target ahead of the hand; it missed far more.
- **Delay.** New setting `ahead`: the cursor runs 5 to 45 ms ahead (`Glide.leadFor`), 25 by default, 17 before. Simulated with 50 ms of detection: 56, 40, 26 ms late,
  6, 8, 10 px past the end. The time the camera and the analyzer take is the same as before.
- Benchmark compact 89.9 (90.4), exact 87.4 (87.0) at 25 ms: within chance. A device test timed out while measurements ran next to it, and passed alone.

0.7.0-beta: the shaking cursor of 0.6.6, two new signs, the sign network trained on.
- **Shaking.** Reported from the phone: the cursor flickers and shakes while the hand is still. `rust/bench/examples/steady.rs` films a photo of a
  pointing hand for some seconds with a sway of 2 px, a tremble of 0.5 px, grain and flickering light. Of 158 other people who point, 40 were stuck in
  the grip for scrolling: their thumb rests on the bent middle finger. The cursor froze, let go and froze again, and sometimes scrolled by itself.
  Now a gripping finger has to come out of the fist (`MEETS`, `STILL_MEETS`; filmed around 1.03, resting ones around 0.83) or the others are open.
  A curled index finger pulls the others in, so then less is asked (`MEETS_CURLED`): the first films in `tests/data` need it, found by their test.
  1 of 158 now. Filmed strokes the same at four speeds and three tilts. The drawn grip in `pose.rs` was bent more than a real one; corrected.
- **Left and right.** Thumb up, index finger to a side, half a second: `Pose::Left` and `Pose::Right`, `Hold` 9 and 10, `PreviousPage` and `NextPage`. A
  rule (`Hand::sideways`), no network. On HaGRID's points: 96 % of 46,000 photographed L shapes turned sideways, 79 % if 25 degrees off; taken for it
  among natural hands 0.003 to 0.08 % per class, except people who frame a picture with two hands, which is the same shape.
  It holds for all modes; settings saved before get the two signs too.
- **Network.** 12 more rounds of `training/viewpoints/train.py` with 35 photos of one more hand. Every sign within 0.4 points on 4,107 unseen people.
  Two signs it did not know in those photos (phone sign, open hand from the back) are known now; they were in the training, so that is no test.
- Tried and given up: letting the finger follower doubt smaller jumps of the detector. It hardly helped, and a finger that had left was found again too late.
- Open: the compact model loses a fingertip that leans to the camera in front of a face (50 px off; exact model 2 px). Needs more such hands.

0.6.6-beta: same models, two faults of the cursor fixed, found because the finger was found exactly while the cursor stood elsewhere.
- Pointing with the thumb near the middle finger passed for the grip for scrolling, and the cursor stood still as long as it lasted. A grip
  that travels 0.8 palm lengths without a stroke now lets go (`WANDERS`). Filmed scrolling: up to 0.42; pointing taken for it: 1.8 and more.
- After a finger was hidden for a moment, the cursor kept a wrong distance to it. Now it glides back (`GLIDES_BACK`).
Time on the icon, exact model: "Nearly night" 3 -> 62 %, "Everything at once" 53 -> 71 %; compact: "Partly covered" 70 -> 78 %, "Nearly
night" 92 -> 95 %, "Very fast" 23 -> 21 %. Filmed strokes the same, faces taken for hands 134 of 2,400 as before.
Score compact 90.4 (90.3), exact 85.6 (84.8). All Rust tests, lint and the release build on the Android 15
emulator (starts, service on, camera, models load) are fine. Not tried on a phone. The 0.6.5 APK stays in `download/`, unlisted, because the
announcement in Discussions links to it; it can go once that link is changed. APKs do not attach to a GitHub release, so they stay in `download/`.

Android 15 emulator with these fixes: 47 of 48. `closeAndReopenTenTimes` found the home screen: the known restart race, this time proven by
the log. `MainActivity.onDestroy` killed `:ui`, the app was opened 0.1 s later, and Android wrote "is removed with pending start" and dropped
the new screen. Not caused by the cursor. Still open; opening the app once more helps. A fix needs a start screen in the main process that
waits for the old process to end.

0.6.5-beta: a second finder for poor light (`rust/analyzer/src/dark_finder.tflite`, made in `training/finder`). It takes the second look at the
whole picture; the original keeps the first one. Score 90.3 (84.5), steps and time per picture as before. In 300 dark or backlit photos of
signs 223 to 266 hands found (48 to 169), other checks equal or slightly better. As the only finder it lost unusual hands in good light.
The disk was full during one check, and cut-off photo files gave numbers that were too low: look at `df` first, and compare a new
baseline with the published one.
All Rust tests and lint pass, device tests on the Android 15 emulator 48 of 48. The release build runs there with the camera on. Not tried on a phone.
Before the device tests, uninstall a release build from the emulator: the test build has another signature, is refused, and nothing runs.

0.6.4-beta: first public release. Same tracking as 0.6.3; signed with the release key, license texts inside the APK (`licenses.txt`).
All Rust tests and lint pass. The release build on the Android 15 emulator, by hand: installs, first pages, service on, camera and analyzer
running. The 48 device tests belong to the debug build and were last run on 0.6.3. Not tried on a phone yet.

0.6.3, hard light: the finder sees every other whole picture with brighter shadows (numbers in `docs/benchmark/README.md`). Tried and
left out: 110 more minutes of training of the compact model with 24,000 more hands, tilted and stretched ones (all or half of the new
weights: score 82.1 and 84.6 against 84.5, but 304 and 196 of 2,400 pictures taken for a hand against 141). In "V, nearly night" and
"Fist, window behind" the finder is the limit, not the points model: all candidates found the same share. Next lever: train the finder.

Android 15 emulator, 0.6.3: 47 of 48. `keepsRunningBehindOtherApps...` found the home screen instead of the app: it was opened 0.4 s after its
old `:ui` process had died, and nothing came up. Alone it passed 3 of 3. Probably the known restart race (see 0.5.0), but the usual log line
"is removed with pending start" was missing, so that is not proven. Not tried on the phone yet.

0.6.2, volume down: on the phone it did not work. Cause: the sign network knew the phone sign only at the tilt of the training
photos (43 to 57 % at most others). Trained on with hands turned in space (`training/viewpoints/`), all numbers in `training/README.md`.
Checked and not the cause: `adjustStreamVolume`, moving into the sign from other shapes, and the phone's own volume buttons in the app
(same steps as on the home screen; press slowly in a test, the first press only shows the panel).

0.6.1, low light: the compact model is a mix of three quarters old and a quarter newly trained weights (`training/README.md`). Fingertip off
in 2.5 % of good light 4.2 % of a palm (before 5.7), painted scene "Nearly night" on the icon 92 % (20). Photos marked by people about the same.
Before a new points model goes in, check all of these, because each found something the others did not: benchmark, `photos.py`,
`nobody`, and `replay` + `strokes` (a model with a better score could not scroll at all). Speed unchanged, so 10 ms on the phone is not reached.
Not tried on the phone yet.
0.6.0, more for daily use for daily use: modes, four new signs (thumb down, phone sign, horns, three fingers; `Hold` 5 to 8) and eleven new
actions (media keys, volume that goes on while held, page swipes, screenshot, lock). None needs a permission. The sign network has nine
classes now. In the video an open hand that left the picture nearly counted as three fingers, so the new signs also have to be
visible at the moment they fire. Not tried on the phone yet. Android 15 emulator: 48 of 48.
A slow emulator kills Android's own programs while they start, again and again ("failed to complete startup"). After boot: `adb root`,
`adb shell 'setprop ro.hw_timeout_multiplier 10; stop; start'`. A stroke in which nothing changes is refused by `dispatchGesture` and
the finger is forgotten, so rests are timers (`TouchInjector`).
0.1.1 on the test phone (120 Hz): clicking works. Reported: cursor sticks and lags, pause keeps restarting. 0.1.5 addresses these and adds the
finger wheel; not confirmed on the phone yet.
0.1.6: during every drag the cursor stands still and its core leans towards the finger; afterwards it goes on from
where it stands (the offset shrinks only while the hand moves). Side swipes keep to their axis and always leave
fast enough to turn a page. A moving hand never becomes a long press. A leap of the hand needs a second picture.
0.1.7: false triggers. A curl has to be 0.20 palm lengths, fast and seen twice; a click needs fingers that were apart
within about a second; open hand and V only count pointing up; nothing counts in the first 0.3 s of a hand.
With 1.2 % noise on the resting test hand: 17 false scrolls per minute before, 0 after. Curls slower than about
0.5 s no longer count. Cursor shape, color and size are settings; `art.rs` and `CursorView.kt` draw the same shapes.
0.1.8: auto aim (`aim.rs`, `AimScanner`, `TargetView`), the trained hand shapes, and guide and calibration repaired
(they had received no frames since 0.1.3, `NativeUi.setFrame` passed too few values).
0.1.9, from a screen recording of the test phone (0.1.8, about 12 positions per second instead of 30): the cursor
follows on a spring that adapts to that rate (`Glide`); GPU and CPU are both timed at the start and the faster one stays
(`DelegateChoice`); a hold that has fired no longer freezes the cursor; calibration ignores holds. Why the phone is that
slow is not known yet: the measurements now also show the rate of the camera itself, which drops in poor light.
0.1.10, flicker in dim light and slow phones: `grain.rs` measures the grain of each picture and blurs it only as much as
needed (never in good light: any blur loses small hands there). Simulated grain on 60 photos, pictures without a hand:
medium light 4.8 -> 0 %, dim 25.8 -> 5.2 %, very dark 100 -> 45 %. MediaPipe's confidence limits made no difference.
The cursor stays for 1 s without a hand (touches still end after 0.35 s) and goes on without a jump. One Euro ignores
measured shaking. `DetectorChoice` tries the full model on GPU and CPU, then the light one if neither takes under 26 ms,
and remembers the choice until the next update. Not confirmed on the phone.
0.2.0, speed: `flow.rs` follows the fingertip's pixels in every camera picture (0.33 ms on the build computer) and moves the
cursor and drags at once (`Engine::follow`). MediaPipe runs on its own thread on the newest picture; its result is carried
forward to the newest picture (`Follower::correct`, `Engine::process_late`), blended with the followed place, and is the
only source of gestures. If the finger is not found again (very fast curls), everything works as before. Measured with
`examples/follow.rs`, detector 3 pictures late, distance to the true tip in palm lengths: simulated waving hand
18-21 -> 1.1-1.9 %, also in simulated dim light; the two videos of fast finger curls 24 -> 12 % and 27 -> 23 %.
`Boost` asks Android 12+ for steady processor speed. The measurements now show cursor and detector rate separately.
Looked into and left out: LiteRT's own GPU/NPU interface (cannot be tried on an emulator), other hand models (none found
that is shown to be better), Android 15 low light boost (documented for preview pictures only).
0.2.1, from the phone test of 0.2.0 ("shakes when my hand is still, sometimes really laggy"): in dim light following from
picture to picture had added the grain up to a drift, so a finger that hardly moves is now compared with one anchor picture;
the cursor rests until the finger has really left (`STILL`, `MOVING` in `engine.rs`). `examples/still.rs`, simulated still
hand, range of the cursor on 720x1600, detector 3 pictures late: good light 12 -> 5 px, dim 28-32 -> 6 px. The detector
thread no longer has raised priority; whether that cures the lag is not known.
0.3.0, after the cursor of 0.2.1 was uncontrollable on the phone. Earlier simulated videos moved the whole picture, so they hid
the cause: with a hand moving in front of a still background the follower lost the finger in 8-22 % of the pictures (good
light), and each time the cursor fell back to the late detector and jumped. Now it looks where the finger should be by its
speed and carries it on for up to 0.155 s; the rest zone of 0.2.1 is a soft pull. `examples/truth.rs` compares with the known place.
Waving, detector 3 pictures late, 95th percentile: jerks 95 -> 33 px, cursor off 169 -> 60 px (with MediaPipe's points).
`rust/analyzer` is our own hand analyzer: MediaPipe's two models, run through LiteRT's C interface (`libLiteRt.so`, 2.4.2, comes
with MediaPipe; opened with dlopen; thread count goes in as the option "xnnpack", which 2.4.1 and older call "cpu_options").
Differences: threads tied to the fast cores, the hand is averaged when cut out instead of blurring the picture, the square moves
ahead with the hand and rests with it. `DetectorChoice` measures: Rust, Rust compact (8-bit), MediaPipe GPU, MediaPipe CPU.
MediaPipe stays as the fallback. Build computer, 2 threads, simulated hand: 4.5 ms, compact 3.1, MediaPipe 7.4; fingertip off
(median, % of a palm) good light 2.1-2.5 (MediaPipe 2.2-2.6), dim 1.6-2.5 (3.0-3.2), compact 1.7-3.1. 280 photos: 255 hands
found, MediaPipe 261. Speed on the phone: not measured. The compact model is made by `training/compact_points.py`.
The model file starts with two extra bytes, so Java's `ZipInputStream` finds nothing in it; `package.rs` reads it. After a jump of the hand
the analyzer looks a second time (`Square::fits`). Android 15 emulator, 0.3.0: LandmarkerTest 8/8 (own, compact and MediaPipe).
0.4.0, from a 50 s video and 23 photos of the test hand (never put them in the repository). The video has 20 pictures per second:
the phone's camera slows down in room light. `examples/replay.rs` plays a video through analyzer, follower and engine. Found with it:
- Scrolling up: 0 of 8 -> 8 of 8. After a scroll down the ring finger had to come nearer than before, but it had been near all along.
- V: 0 -> 1 of 1. The thumb holds the ring finger down, which counted as the grip for scrolling up. A known shape now wins.
- Compact model: its last layers got shifted numbers from the 8-bit ones, so depth was wrong and touching fingers seemed 0.27-0.30 palm
  lengths apart too far; 0 of 7 scrolls down worked. `training/refit_points.py` trained these layers again: 0.02-0.03 (on pictures it
  was not trained with). Trained without the video: 7 of 8 scrolls up, 6 of 8 down, V recognized. The app has the one trained with it.
- Cursor stuck for good after one wrong picture (since 0.2.0): `follow` used up the time and the engine never started the cursor again.
- The follower held on to the wall behind a blurred finger, and then took the detector's right answer for a leap (`STANDS`, `GOES_ON`).
- Every other picture without a hand is looked at closer (`Square::end`): far hands found 47-61 -> 97 %, waving in the dark 0-38 -> 79 %.
`rust/bench` is our benchmark: 17 painted scenes with known truth; slower detection gives a worse cursor, as on the phone.
On this computer, 25 ms per picture: found 98.2 %, cursor on the icon (55 px) exact 97.1 %, compact 95.0 %; MediaPipe 66.6 % and
71.6 % (it finds nothing in the dim scenes). Nothing wrong and no false action in any of them. The app has the same benchmark (Settings,
`Benchmark.kt`), also with processor and battery use; no numbers from the phone yet.
Android 15 emulator, 0.4.0: all 43 device tests pass. Not tried on Android 11 or 17.
Android 15 emulator, 0.2.0: all 39 device tests pass.
Android 15 emulator, 0.1.10: all 38 device tests pass.
Android 15 emulator, 0.1.9: 23 device tests passed, the hand photo and lifecycle tests were cut off by a time limit.
Android 11 and 15 emulators, 0.1.5: all 30 device tests pass.
Open: the test of 0.1.5 on the phone; API 37; CI cannot start until GitHub billing is fixed.
Owner's phone: Infinix Smart 10 Plus (X6725B), Unisoc T7250 (2 fast A75, 6 slow A55, Mali-G57 MP1), 4 GB, 720x1600.
0.4.1, after "it moves without my finger, uncontrollable" (30 pictures per second now). Three causes, each reproduced:
- Any hand moved the cursor, also one on a chin or around a cup. Now the index finger has to point (or be raised in the scroll grip) in 3
  findings in a row; the cursor stands while it does not and hides after 0.7 s. Shapes that are held work without that.
- Ears and cheeks passed for hands. A new hand now needs 0.7 instead of 0.5 (0.8 costs dim light: 95 -> 93 % on icon).
  150 photos of faces, 8 pictures each, compact: the cursor moved on 14 before, on 2 now, both with a raised hand; on 150 others 3, one of them an ear.
- `STANDS` in `flow.rs` (new in 0.4.0) took a finger that stopped for the background: the cursor slid on 12 to 44 camera pixels. Removed: 0.
  Fast waving jumps more (45 -> 60 px, same share on the icon). Do not bring it back without `stops.rs`.
The video and the benchmark are otherwise unchanged. Tools: `rust/bench/examples/nobody.rs` (pictures without a hand), `stops.rs`.

0.5.0: graphics and screens redone (see the decision on the look). Contains 0.4.5.
Android 15 emulator, 0.5.0: Control 18, Glide+Tracking 8, Landmarker 8 passed; Lifecycle 8 of 9 (0.4.5 on an idle computer: 9 of 9).
Benchmark of 0.5.0 on the test phone (not finished: battery and camera pace missing): compact 23.6 ms (48.8), found 99.0 %, exact 84.8 %,
on icon 92.1 %, jumps 16 px; exact one 42.4 ms (86.9), on icon 90.9 %; MediaPipe GPU 53.6 ms (72.9), 79.9 %. Nothing wrong in any.
Known and open: `closeAndReopenTenTimes` can fail because the app is opened in the very moment its old `:ui` process ends ("is removed with
pending start" in the log). Android then drops the start and the home screen stays; opening it once more works. 0.4.2 had it too, probably.
0.4.5, after "it doesn't smoothly move" (the recording: the cursor moved in every screen picture, but its speed pulsed with the
camera): `Glide` is a spring that moves along with the hand, with a smoothed delay for pictures that come unevenly. Simulated at 120 Hz with
uneven pictures: roughness 4.78 -> 3.07, delay 71 -> 63 ms, overshoot 13 -> 8 px, but rests after 75 instead of 58 ms.
Test: `picturesThatComeUnevenlyDoNotShow`. `flow.rs` trust limits were tried again: today's are the most exact.
0.4.4, after "it sometimes mistakenly holds drag" and "move it 360 degree": a click needs the index finger clearly nearer the thumb than the
middle finger (`CLEARLY_INDEX`); a held pinch ends when the hand relaxes or closes, or opens slowly; a drag leaves its axis when the hand turns
another way (`ON_AXIS`, `TURNED_OFF`). Photos of other people's gripping hands taken for a click: 87 -> about 8 %; OK signs still 95.5 %.
A pinch made straight out of a relaxed hand, without opening first, does not count. That is intended.
Benchmark of 0.4.3 on the test phone (battery 23 %, everything slower that day): compact 30.4 ms (51.2), found 99.0 %, exact 85.0 %, on icon
93.3 %, jumps 13 px, 0 wrong; at camera pace 29.3 pictures per second, 161 % of one core, 1378 -> 2118 mW.
Camera to cursor under 10 ms cannot be reached: one camera picture alone takes 33 ms. Detection under 10 ms is the goal; it needs a smaller
network of our own (in work, not in the app).

0.4.3, after "scroll down is not working" (it worked in the films, where the hand is stretched and faces the camera):
- A gripping finger bent below 0.78 was refused. It now counts down to 0.66 if the thumb is at its very tip (`AT_TIP`); the thumb of a pointing
  hand rests on the side of the finger.
- The thumb-to-index distance grows again when a bent finger curls on, and shrinks when the hand tilts. The wheel now uses `Hand::index_reach`.
- Trembling before a curl counted as "the hand moved, not the finger". It is now forgotten (`SHAKEN_MEMORY`).
- The scroll grips have their own smallest limit (`grip_limit`), so a tight pinch calibration cannot switch them off.
- Owner's 8 strokes down: about 7 before, 8 now; up 8 of 8. Test `a_bent_or_tilted_hand_scrolls_too`: 0 of 5 before, 5 of 5 now. Still not
  recognized: hands tilted 50 degrees or more towards the camera.
- New switch "Show my hand" (`show_hand`, `HandView.kt`): live skeleton and gesture name in a corner. Never the camera picture.
- Tried without success: other cut sizes than 2.0 around the hand; skipping the second look (too rare at 25 ms to matter).
Benchmark of 0.4.2 on the test phone: compact 25.4 ms (54.0), found 99.1 %, exact 85.5 %, on icon 93.9 %, jumps 17 px, 1 wrong; at camera
pace 28.3 pictures per second, 125 % of one core, 1860 -> 2568 mW. Exact 46.7 ms, 85.6 % on icon. MediaPipe GPU 56.0 ms, 76.6 %.
Device tests of 0.4.2 on Android 15: Control 17, Glide+Tracking 7, Landmarker 8, Benchmark 2 passed; Lifecycle 8 of 9
(`closeAndReopenTenTimes`: a screen opened too late while the computer was busy).

0.4.2, after "click gets replaced by drag" and "scroll gestures are not properly working":
- Pinching near the camera moves thumb and index finger by 0.11 to 0.17 screen widths, more than `DRAG_SLOP`; the hand by at most 0.12 palm
  lengths. A drag now also needs the hand to move 0.18 (`DRAG_HAND`).
- Slow and small index curls were lost. `scroll.rs` thresholds are lower. The 8 strokes each way, replayed 0.6 to 1.8 times as fast
  (`rust/bench/examples/strokes.rs`): up 5 to 8 before, always 8 now; down about 6 before, 6.5 to 7.4 now.
Benchmark of 0.4.1 on the test phone: compact 23.6 ms (48.5), found 99.0 %, exact 84.9 %, on icon 92.3 %, jumps 15 px; at camera pace 29.6
pictures per second, 126 % of one core, 821 -> 1822 mW. Exact 42.6 ms, 90.6 % on icon. MediaPipe GPU 49.4 ms, 80.9 %.

Benchmark of 0.4.0 on the test phone (one run, music was playing), median and 95th percentile per picture:
| | ms | found | exact | on icon | jumps | wrong |
|---|---|---|---|---|---|---|
| Rust | 46.1, 93.7 | 97.7 % | 91.8 % | 90.2 % | 30 px | 0 |
| Rust compact | 25.2, 51.7 | 99.0 % | 85.0 % | 85.4 % | 14 px | 0 |
| MediaPipe GPU | 60.4, 73.7 | 87.3 % | 76.9 % | 78.9 % | 41 px | 1 |
Exact one at camera pace: 21.2 pictures per second, 172 % of one core, 965 mW at rest -> 3057 mW, without the camera.
The target of 20 ms is missed. By its rule `DetectorChoice` should take the compact one here; its battery use was not measured,
because the benchmark takes the one with the best cursor. Compact reached 91-95 % on the icon on the build computer at fixed
25-40 ms; why it is 85 % on the phone is not known (uneven times, heat after the first run?). Camera to cursor: not measured.
