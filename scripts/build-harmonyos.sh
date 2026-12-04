#!/bin/bash
#
# Build the HarmonyOS app (Candelabra's shared screens in an ArkUI shell).
#
# Usage:
#   ./build-harmonyos.sh          # debug HAP (unsigned)
#   ./build-harmonyos.sh release  # release HAP (unsigned; sign in DevEco)
#   ./build-harmonyos.sh libs     # only the native library
#
# The library is eulumdat-app-ffi (`libcandelabra.so`, its C surface `cnd_*`)
# for aarch64-unknown-linux-ohos, without the GPU engines. The NAPI module
# (entry/src/main/cpp/candelabra_napi.cpp) is built by hvigor with the SDK's
# CMake. Needs the OpenHarmony SDK's native toolchain (OHOS_NATIVE, default
# ~/Library/OpenHarmony/Sdk/20/native) and DevEco Studio's command-line tools
# (DEVECO, default /Applications/DevEco-Studio.app/Contents).

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_DIR="$(dirname "$SCRIPT_DIR")"
APP="$PROJECT_DIR/EulumdatHarmonyOS/Eulumdat"
LIBS_DIR="$APP/entry/libs/arm64-v8a"
RAWFILE="$APP/entry/src/main/resources/rawfile"
BUILD_TYPE="${1:-debug}"
TARGET="aarch64-unknown-linux-ohos"
OHOS_NATIVE="${OHOS_NATIVE:-$HOME/Library/OpenHarmony/Sdk/20/native}"
DEVECO="${DEVECO:-/Applications/DevEco-Studio.app/Contents}"

info() { echo -e "\033[1;33m[INFO]\033[0m $1"; }
ok() { echo -e "\033[0;32m[OK]\033[0m $1"; }
error() { echo -e "\033[0;31m[ERROR]\033[0m $1"; exit 1; }

[ -d "$OHOS_NATIVE/llvm/bin" ] || error "OpenHarmony native SDK not found at $OHOS_NATIVE"
LLVM="$OHOS_NATIVE/llvm/bin"
# C parts of dependencies compiled for HarmonyOS (the linker comes from .cargo/config.toml)
export CC_aarch64_unknown_linux_ohos="$LLVM/aarch64-unknown-linux-ohos-clang"
export CXX_aarch64_unknown_linux_ohos="$LLVM/aarch64-unknown-linux-ohos-clang++"
export AR_aarch64_unknown_linux_ohos="$LLVM/llvm-ar"

cd "$PROJECT_DIR"
rustup target add "$TARGET" >/dev/null 2>&1 || true

# --- 1. the native library
info "Step 1/3: libcandelabra.so for $TARGET"
cargo build -p eulumdat-app-ffi --no-default-features --release --target "$TARGET"
mkdir -p "$LIBS_DIR"
rm -f "$LIBS_DIR/libeulumdat_harmonyos_ffi.so"
"$LLVM/llvm-strip" --strip-unneeded -o "$LIBS_DIR/libcandelabra.so" "target/$TARGET/release/libcandelabra.so"
ok "Native library: $(du -h "$LIBS_DIR/libcandelabra.so" | cut -f1)"

# --- 2. the text recognition's models as raw files (screens fetch `ocr/…`)
info "Step 2/3: text recognition models"
OCR_SRC="$PROJECT_DIR/crates/eulumdat-wasm/src/static/ocr"
if [ -f "$OCR_SRC/det.onnx" ] && [ -f "$OCR_SRC/rec.onnx" ]; then
    rm -rf "$RAWFILE/ocr"
    mkdir -p "$RAWFILE/ocr"
    cp "$OCR_SRC"/* "$RAWFILE/ocr/"
    ok "OCR models copied"
else
    info "No OCR models in $OCR_SRC (scripts/fetch-ocr-models.py): reading text will say they are missing"
fi

[ "$BUILD_TYPE" = "libs" ] && { ok "Library ready"; exit 0; }

# --- 3. the app
info "Step 3/3: the app ($BUILD_TYPE)"
[ -x "$DEVECO/tools/hvigor/bin/hvigorw" ] || error "DevEco Studio's hvigor not found under $DEVECO"
export DEVECO_SDK_HOME="$DEVECO/sdk"
export NODE_HOME="$DEVECO/tools/node"
export PATH="$DEVECO/tools/node/bin:$DEVECO/tools/ohpm/bin:$PATH"
cd "$APP/entry" && ohpm install >/dev/null && cd "$APP"
MODE=debug
[ "$BUILD_TYPE" = "release" ] && MODE=release
"$DEVECO/tools/hvigor/bin/hvigorw" assembleHap --mode module -p product=default -p buildMode=$MODE --no-daemon
HAP="$(find "$APP/entry/build" -name "*.hap" | head -1)"
[ -f "$HAP" ] || error "build failed"
ok "Built: $HAP ($(du -h "$HAP" | cut -f1))"
