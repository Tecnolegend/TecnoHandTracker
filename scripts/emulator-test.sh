#!/usr/bin/env bash
# Installs the x86_64 debug build on the connected emulator and runs the device tests.
# Build first: ./gradlew assembleDebug assembleDebugAndroidTest -Pabis=x86_64
# Extra arguments go to "am instrument", e.g. -e class com.example.Test#method
set -euo pipefail
cd "$(dirname "$0")/.."
pkg=com.tecnolegend.tecnohandtracker
out=build/emulator
mkdir -p "$out"
adb install -r -t app/build/outputs/apk/debug/app-debug.apk
adb install -r -t app/build/outputs/apk/androidTest/debug/app-debug-androidTest.apk
# Slow emulators report system apps as frozen; those dialogs would cover the app.
adb shell settings put global hide_error_dialogs 1
adb shell am broadcast -a android.intent.action.CLOSE_SYSTEM_DIALOGS >/dev/null 2>&1 || true
adb logcat -c || true
adb shell am instrument -w "$@" "$pkg.test/androidx.test.runner.AndroidJUnitRunner" | tee "$out/result.txt"
adb logcat -d > "$out/logcat.txt" || true
adb exec-out run-as "$pkg" tar c -C files test 2>/dev/null | tar x -C "$out" || true
# "am instrument" exits 0 even when tests fail.
grep -qE '^OK \([1-9][0-9]* tests?\)' "$out/result.txt"
