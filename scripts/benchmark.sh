#!/usr/bin/env bash
# The official benchmark on a computer. Writes docs/benchmark/computer/*.txt; a few minutes on four cores.
#   scripts/benchmark.sh <libLiteRt.so> [python with mediapipe] [folder with the photos of rust/bench/photos.py]
# The library is in the Python package ai-edge-litert 2.4.2. Every model gets a fixed time per picture, so the
# result does not depend on the computer and is the same each time.
set -euo pipefail
cd "$(dirname "$0")/../rust"
lib=$1
python=${2:-}
photos=${3:-}
assets=../app/src/main/assets
out=../docs/benchmark/computer
mkdir -p "$out"
cargo build -q --release -p tht-bench --examples
run=target/release/examples/run
jobs=()
for ms in 10 25 40; do
    "$run" "$lib" $assets/hand_landmarker.task - 1 x$ms 2> "$out/exact-${ms}ms.txt" &
    jobs+=($!)
    for model in $assets/hand_points_*.tflite; do
        name=$(basename "$model" .tflite)
        "$run" "$lib" $assets/hand_landmarker.task "$model" 1 x$ms 2> "$out/${name#hand_points_}-${ms}ms.txt" &
        jobs+=($!)
    done
    # MediaPipe hides how often it runs a model, so it gets the time once per picture.
    if [ -n "$python" ]; then
        "$python" bench/with_mediapipe.py "$run" $assets/hand_landmarker.task "=$ms" 2> "$out/mediapipe-${ms}ms.txt" &
        jobs+=($!)
    fi
    for job in "${jobs[@]}"; do wait "$job"; done
    jobs=()
done
# The libraries write a lot of their own.
sed -i -n -E '/ \| .* \| |^Summary/p' "$out"/*.txt
python3 ../scripts/benchmark_table.py "$out"
if [ -n "$photos" ]; then
    # The libraries write a lot of their own here, too.
    "$python" bench/photos.py "$photos" "$PWD/target/release/examples/photos" "$lib" $assets/hand_landmarker.task \
        $assets/hand_points_*.tflite 2>/dev/null | tee "$out/photos.md"
fi
