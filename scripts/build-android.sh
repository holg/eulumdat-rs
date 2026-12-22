#!/bin/bash
#
# Build the Android app (Candelabra's shared screens in a Compose shell).
#
# Usage:
#   ./build-android.sh             # debug APK of the copy outside the store
#   ./build-android.sh debug-play  # debug APK of the Play copy (the shop)
#   ./build-android.sh release     # release AAB for Play (sells Candelabra Pro)
#   ./build-android.sh apk         # release APK for outside the store (Pro shown, not sold)
#   ./build-android.sh libs     # only the native library and the bindings
#
# The library is eulumdat-app-ffi (`libcandelabra.so`) with the Light scene's
# tracer and the globe (features `light-scene`, `globe`: wgpu on Vulkan, GL
# as fallback); the Bevy apps are not on Android yet. ABIs: arm64-v8a (phones,
# tablets) and x86_64 (the emulator on Intel, Chromebooks); ABIS="arm64-v8a"
# builds one. Segments are aligned to 16 KB (.cargo/config.toml): Android 15+
# devices with 16 KB pages refuse others.

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_DIR="$(dirname "$SCRIPT_DIR")"
ANDROID_PROJECT="$PROJECT_DIR/EulumdatAndroid"
JNI_LIBS_DIR="$ANDROID_PROJECT/app/src/main/jniLibs"
KOTLIN_OUT_DIR="$ANDROID_PROJECT/app/src/main/java"
ASSETS_DIR="$ANDROID_PROJECT/app/src/main/assets"
BUILD_TYPE="${1:-debug}"
ABIS="${ABIS:-arm64-v8a x86_64}"
CRATE="eulumdat-app-ffi"
FEATURES="${FEATURES:-light-scene,globe}"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

info() { echo -e "${YELLOW}[INFO]${NC} $1"; }
ok() { echo -e "${GREEN}[OK]${NC} $1"; }
error() { echo -e "${RED}[ERROR]${NC} $1"; exit 1; }

triple_of() {
    case "$1" in
        arm64-v8a) echo "aarch64-linux-android" ;;
        x86_64) echo "x86_64-linux-android" ;;
        armeabi-v7a) echo "armv7-linux-androideabi" ;;
        x86) echo "i686-linux-android" ;;
        *) error "unknown ABI $1" ;;
    esac
}

echo "=== Candelabra Android build ==="

command -v cargo-ndk >/dev/null 2>&1 || error "cargo-ndk not installed. Run: cargo install cargo-ndk"

export ANDROID_HOME="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
[ -d "$ANDROID_HOME" ] || error "Android SDK not found at $ANDROID_HOME"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$(ls -d "$ANDROID_HOME/ndk/"* 2>/dev/null | sort -V | tail -1)}"
[ -d "$ANDROID_NDK_HOME" ] || error "Android NDK not found (SDK Manager → NDK)"
# Gradle 8.2 / AGP 8.2 want JDK 17
if [ -z "$JAVA_HOME" ] && [ -d /opt/homebrew/opt/openjdk@17/libexec/openjdk.jdk/Contents/Home ]; then
    export JAVA_HOME=/opt/homebrew/opt/openjdk@17/libexec/openjdk.jdk/Contents/Home
fi
info "SDK: $ANDROID_HOME"
info "NDK: $ANDROID_NDK_HOME"
info "ABIs: $ABIS"

cd "$PROJECT_DIR"

# --- 1. the native library
TARGET_ARGS=()
for abi in $ABIS; do
    rustup target add "$(triple_of "$abi")" >/dev/null 2>&1 || true
    TARGET_ARGS+=(-t "$abi")
done
info "Step 1/4: libcandelabra.so"
cargo ndk "${TARGET_ARGS[@]}" --platform 26 -o "$JNI_LIBS_DIR" \
    build -p "$CRATE" --no-default-features --features "$FEATURES" --release
# what the old app shipped (other ABIs, the old library) goes
for dir in "$JNI_LIBS_DIR"/*/; do
    abi="$(basename "$dir")"
    case " $ABIS " in *" $abi "*) rm -f "$dir/libeulumdat_ffi.so" ;; *) rm -rf "$dir" ;; esac
done
# every segment aligned to 16 KB
READELF="$(ls "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin/llvm-readelf | head -1)"
for abi in $ABIS; do
    if "$READELF" -l "$JNI_LIBS_DIR/$abi/libcandelabra.so" | awk '/LOAD/ { print $NF }' | grep -qv "0x4000\|0x10000"; then
        error "$abi/libcandelabra.so is not aligned to 16 KB"
    fi
done
ok "Native library built, 16 KB aligned"

# --- 2. Kotlin bindings (from the unstripped library: the copy in jniLibs has
# no symbol table, and uniffi reads its metadata from there)
info "Step 2/4: Kotlin bindings"
FIRST_ABI="$(echo $ABIS | awk '{ print $1 }')"
UNSTRIPPED="target/$(triple_of "$FIRST_ABI")/release/libcandelabra.so"
rm -rf "$KOTLIN_OUT_DIR/uniffi"
cargo run -q -p "$CRATE" --no-default-features --features bindgen --bin candelabra-bindgen -- \
    generate --library "$UNSTRIPPED" --language kotlin --no-format --out-dir "$KOTLIN_OUT_DIR"
[ -f "$KOTLIN_OUT_DIR/uniffi/candelabra/candelabra.kt" ] || error "no Kotlin bindings"
ok "Kotlin bindings generated"

# --- 3. the text recognition's models as assets (screens fetch `ocr/…`)
info "Step 3/4: text recognition models"
OCR_SRC="$PROJECT_DIR/crates/eulumdat-wasm/src/static/ocr"
if [ -f "$OCR_SRC/det.onnx" ] && [ -f "$OCR_SRC/rec.onnx" ]; then
    rm -rf "$ASSETS_DIR/ocr"
    mkdir -p "$ASSETS_DIR/ocr"
    cp "$OCR_SRC"/* "$ASSETS_DIR/ocr/"
    ok "OCR models copied ($(du -sh "$ASSETS_DIR/ocr" | cut -f1))"
else
    info "No OCR models in $OCR_SRC (scripts/fetch-ocr-models.py): reading text will say they are missing"
fi

[ "$BUILD_TYPE" = "libs" ] && { ok "Library and bindings ready"; exit 0; }

# --- 4. the app
info "Step 4/4: the app ($BUILD_TYPE)"
cd "$ANDROID_PROJECT"
chmod +x gradlew 2>/dev/null || true
case "$BUILD_TYPE" in
    release|aab)
        ./gradlew bundlePlayRelease --no-daemon
        OUT="$ANDROID_PROJECT/app/build/outputs/bundle/playRelease/eulumdat-play-release.aab"
        ;;
    apk)
        ./gradlew assembleDirectRelease --no-daemon
        OUT="$(ls "$ANDROID_PROJECT"/app/build/outputs/apk/direct/release/eulumdat-direct-release*.apk 2>/dev/null | head -1)"
        ;;
    debug-play)
        ./gradlew assemblePlayDebug --no-daemon
        OUT="$ANDROID_PROJECT/app/build/outputs/apk/play/debug/eulumdat-play-debug.apk"
        ;;
    debug|*)
        ./gradlew assembleDirectDebug --no-daemon
        OUT="$ANDROID_PROJECT/app/build/outputs/apk/direct/debug/eulumdat-direct-debug.apk"
        ;;
esac
[ -f "$OUT" ] || error "build failed"
ok "Built: $OUT ($(du -h "$OUT" | cut -f1))"
case "$BUILD_TYPE" in debug*) ;; *) exit 0 ;; esac
echo "Install: adb install -r $OUT"
exit 0
