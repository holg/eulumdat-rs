#!/usr/bin/env bash
# The Candelabra library for the Apple apps: Rust (eulumdat-app-ffi, which
# also carries the older eulumdat_ffi namespace) → Swift bindings for both
# namespaces + one xcframework → the CandelabraKit Swift package
# (swift/CandelabraKit). No WebAssembly: the app runs the libraries natively.
#
#   scripts/build-apple.sh --dev       macOS arm64 only, debug (fast; swift test)
#   scripts/build-apple.sh --mac       macOS arm64 only, release (timings)
#   scripts/build-apple.sh --device    iOS devices + macOS, release (no simulator)
#   scripts/build-apple.sh --store     iOS devices + macOS for Apple silicon and
#                                      Intel (universal), release: the App Store app
#   scripts/build-apple.sh --release   iOS, iOS simulator, macOS universal; release
#
# Then: (cd swift/CandelabraKit && swift test)
# Before an upload: scripts/check-store-build.sh <the .xcarchive> (the store
# modes run it on the library themselves).
set -euo pipefail

MODE="${1:---dev}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET_DIR="$(cd "$ROOT" && cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
KIT="$ROOT/swift/CandelabraKit"
GEN="$KIT/Sources/CandelabraKit"
XCF="$KIT/CandelabraFFI.xcframework"
CRATE="eulumdat-app-ffi"
LIB="libcandelabra"

case "$MODE" in
  --dev) PROFILE="debug"; CARGO_PROFILE=(); TARGETS=(aarch64-apple-darwin) ;;
  --mac) PROFILE="release"; CARGO_PROFILE=(--release); TARGETS=(aarch64-apple-darwin) ;;
  --device) PROFILE="release"; CARGO_PROFILE=(--release); TARGETS=(aarch64-apple-ios aarch64-apple-darwin) ;;
  --store) PROFILE="release"; CARGO_PROFILE=(--release); TARGETS=(aarch64-apple-ios aarch64-apple-darwin x86_64-apple-darwin) ;;
  --release) PROFILE="release"; CARGO_PROFILE=(--release); TARGETS=(aarch64-apple-ios aarch64-apple-ios-sim aarch64-apple-darwin x86_64-apple-darwin) ;;
  *) echo "usage: $0 --dev | --mac | --device | --store | --release"; exit 2 ;;
esac

cd "$ROOT"
# our own builds carry what the repository has beyond the published crates:
# the measured vendor spectra of the Spectrum Lab (docs/SPDs)
FEATURES=()
[[ -d "$ROOT/docs/SPDs" ]] && FEATURES=(--features vendor-spectra)
for t in "${TARGETS[@]}"; do
  echo "▸ cargo build $CRATE ($t, $PROFILE)"
  cargo build -q "${CARGO_PROFILE[@]}" "${FEATURES[@]}" -p "$CRATE" --target "$t"
done

# bindings from the macOS dylib (both namespaces in library mode)
echo "▸ bindings"
DYLIB="$TARGET_DIR/aarch64-apple-darwin/$PROFILE/$LIB.dylib"
OUT="$TARGET_DIR/candelabra-bindings"
rm -rf "$OUT" && mkdir -p "$OUT" "$GEN"
cargo run -q -p "$CRATE" --features bindgen --bin candelabra-bindgen -- \
  generate --library "$DYLIB" --language swift --out-dir "$OUT"

# one Swift module (CandelabraKit) holds both namespaces' Swift files: their
# `#if canImport(<x>FFI)` guards become plain imports of the C modules
for swift in "$OUT"/*.swift; do
  python3 - "$swift" <<'PY'
import re, sys
p = sys.argv[1]
s = open(p).read()
s2 = re.sub(r"#if canImport\((\w+)\)\n(\s*import \1\n)#endif\n", r"\2", s)
if "#if canImport(" in s2:
    sys.exit(f"{p}: an unexpected canImport guard is left")
open(p, "w").write(s2)
PY
  cp "$swift" "$GEN/"
done

# the C side: both headers, one module map with both modules
HDR="$TARGET_DIR/candelabra-headers"
rm -rf "$HDR" && mkdir -p "$HDR"
cp "$OUT"/*.h "$HDR/"
: > "$HDR/module.modulemap"
for mm in "$OUT"/*.modulemap; do
  cat "$mm" >> "$HDR/module.modulemap"
  echo >> "$HDR/module.modulemap"
done

echo "▸ xcframework"
rm -rf "$XCF"
ARGS=()
# the Mac's two architectures go into one slice (an xcframework takes one
# library per platform): lipo
if [[ " ${TARGETS[*]} " == *" x86_64-apple-darwin "* ]]; then
  UNIVERSAL="$TARGET_DIR/universal-apple-darwin/$PROFILE"
  mkdir -p "$UNIVERSAL"
  lipo -create "$TARGET_DIR/aarch64-apple-darwin/$PROFILE/$LIB.a" "$TARGET_DIR/x86_64-apple-darwin/$PROFILE/$LIB.a" \
    -output "$UNIVERSAL/$LIB.a"
  ARGS+=(-library "$UNIVERSAL/$LIB.a" -headers "$HDR")
fi
for t in "${TARGETS[@]}"; do
  case "$t" in
    *-apple-darwin) [[ " ${TARGETS[*]} " == *" x86_64-apple-darwin "* ]] && continue ;;
  esac
  ARGS+=(-library "$TARGET_DIR/$t/$PROFILE/$LIB.a" -headers "$HDR")
done
xcodebuild -create-xcframework "${ARGS[@]}" -output "$XCF" >/dev/null
echo "✓ $XCF ($(du -sh "$XCF" | cut -f1)); Swift in $GEN"

# a store library must not name Apple's private functions (App Review rejects
# the app, used or not): stop here, before anything is archived
case "$MODE" in
  --store | --release)
    echo "▸ private function names"
    "$ROOT/scripts/check-store-build.sh" "$XCF"
    ;;
esac
