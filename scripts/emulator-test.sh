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
adb logcat -c || true
adb shell am instrument -w "$@" "$pkg.test/androidx.test.runner.AndroidJUnitRunner" | tee "$out/result.txt"
adb logcat -d > "$out/logcat.txt" || true
adb pull "/sdcard/Android/data/$pkg/files/test" "$out/" || true
# "am instrument" exits 0 even when tests fail.
grep -qE '^OK \([1-9][0-9]* tests?\)' "$out/result.txt"
