#!/bin/bash
set -euo pipefail
INTEL_DIR="$(cd -- "$(dirname -- "$0")" && pwd)"
REPO_DIR="$(dirname "$INTEL_DIR")"
BUILD_ROOT="${CHIME_BUILD_ROOT:-$REPO_DIR/.intel-build}"
SOURCE="$BUILD_ROOT/chime-main"
export MACOSX_DEPLOYMENT_TARGET=15.0 CMAKE_OSX_DEPLOYMENT_TARGET=15.0
export CARGO_BUILD_JOBS=3 CMAKE_BUILD_PARALLEL_LEVEL=3
export CARGO_TARGET_DIR="$BUILD_ROOT/target"
export CHIME_MLX_SOURCE_DIR="$BUILD_ROOT/mlx"
export CHIME_JSON_SOURCE_DIR="$BUILD_ROOT/json"
export CMAKE_PREFIX_PATH="$(brew --prefix fmt)${CMAKE_PREFIX_PATH:+:$CMAKE_PREFIX_PATH}"
export CLANG_MODULE_CACHE_PATH="$BUILD_ROOT/swift-module-cache"
export SWIFTPM_MODULECACHE_OVERRIDE="$BUILD_ROOT/swift-module-cache"
test "$(uname -m)" = x86_64
python3 "$INTEL_DIR/test_release_order.py"
mkdir -p "$BUILD_ROOT" "$REPO_DIR/dist/intel"
python3 "$INTEL_DIR/prepare_source.py" "$SOURCE"
git clone --depth 1 --branch v0.32.2 https://github.com/ml-explore/mlx.git "$CHIME_MLX_SOURCE_DIR"
git clone --depth 1 --branch v3.11.3 https://github.com/nlohmann/json.git "$CHIME_JSON_SOURCE_DIR"

cd "$SOURCE"
# Override the upstream toolchain pin with the compiler used for the validated CPU port.
export RUSTUP_TOOLCHAIN=1.98.0
cargo build --release -p chime-cli -p chime-ffi
cargo test --release -p chime-neural --test intel_half
cargo test --release -p chime-neural intel_cpu_
cargo test --release -p chime-core intel_cpu_
cargo build --release -p chime-neural --example intel_probe
cargo build --release -p chime-core --example intel_engine_probe
cargo build --release -p chime-core --example intel_progress_probe
cd macos
swift build --disable-sandbox -c release -j 2 --scratch-path "$BUILD_ROOT/swift-build" \
    -Xlinker "-L$CARGO_TARGET_DIR/release" -Xlinker -w

cd "$REPO_DIR"
python3 "$INTEL_DIR/package.py" "$BUILD_ROOT" release-metadata.json
PACKAGE="$REPO_DIR/dist/intel/package"
CHIME_PACKAGE_DIR="$BUILD_ROOT/model-validation" bash "$INTEL_DIR/fetch-model.command"
"$CARGO_TARGET_DIR/release/examples/intel_probe" "$BUILD_ROOT/model-validation/model-download/neural" | tee "$REPO_DIR/dist/intel/model-probe.log"
"$CARGO_TARGET_DIR/release/examples/intel_engine_probe" "$BUILD_ROOT/model-validation/model-download/neural" "$PACKAGE/Chime.app/Contents/Resources" | tee -a "$REPO_DIR/dist/intel/model-probe.log"
"$CARGO_TARGET_DIR/release/examples/intel_progress_probe" "$BUILD_ROOT/model-validation/model-download/neural" "$PACKAGE/Chime.app/Contents/Resources" | tee -a "$REPO_DIR/dist/intel/model-probe.log"
grep -q CANDIDATE_PROGRESS_PROBE_PASSED "$REPO_DIR/dist/intel/model-probe.log"
grep -q ENGINE_TIMING_PROBE_PASSED "$REPO_DIR/dist/intel/model-probe.log"
grep -q MODEL_PROBE_PASSED "$REPO_DIR/dist/intel/model-probe.log"
codesign --verify --deep --strict "$PACKAGE/Chime.app"
test "$(lipo -archs "$PACKAGE/Chime.app/Contents/MacOS/Chime")" = x86_64
if otool -L "$PACKAGE/Chime.app/Contents/MacOS/Chime" | grep -E '/(usr/local|opt/homebrew)/|libswift_stdio'; then
    echo 'Refusing non-portable dynamic dependencies' >&2
    exit 1
fi
# The IMK daemon deliberately rejects unsupported CLI flags with status 2.
# This still exercises dyld/Swift startup without registering an input source on CI.
SMOKE_STATUS=0
"$PACKAGE/Chime.app/Contents/MacOS/Chime" --help > "$BUILD_ROOT/launch-smoke.log" 2>&1 || SMOKE_STATUS=$?
test "$SMOKE_STATUS" -eq 2
grep -Fq 'Chime is a macOS InputMethodKit daemon.' "$BUILD_ROOT/launch-smoke.log"
TAG="$(python3 -c 'import json; print(json.load(open("release-metadata.json"))["release_tag"])')"
# ZIP root must be Chime.app for the input method's native updater.
ditto -c -k --norsrc --noextattr --keepParent "$PACKAGE/Chime.app" "dist/intel/Chime-$TAG-macos-x86_64.zip"
# The installer package reuses the same application, without duplicating the model download.
ditto -c -k --norsrc --noextattr --keepParent "$PACKAGE" "dist/intel/Chime-$TAG-Intel-Installer.zip"
tar --exclude=.git --exclude=target --exclude=.build -czf "dist/intel/Chime-$TAG-source.tar.gz" \
    -C "$BUILD_ROOT" chime-main vendor
python3 "$INTEL_DIR/make_manifest.py"
python3 "$INTEL_DIR/test_updater.py" "$SOURCE" "$REPO_DIR/dist/intel/intel-update.json" "$PACKAGE/Chime.app"
