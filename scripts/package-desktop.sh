#!/usr/bin/env bash
# Package the desktop app (crates/candelabra-desktop, program `candelabra`)
# for a GitHub release:
#
#   macOS    Candelabra.app, zipped  candelabra-<v>-macos-<arch>.zip
#   Linux    a folder, tar.gz        candelabra-<v>-linux-<arch>.tar.gz
#   Windows  a folder, zip           candelabra-<v>-windows-<arch>.zip
#
# Each holds the program, the text-recognition files (assets/ocr: PP-OCRv6
# tiny, Apache-2.0, with its licence and NOTICE; fetched when missing) and the
# app's licence. SHA-256 sums go beside them (SHA256SUMS-<target>.txt).
# Vendor and restricted data are never built in (no vendor-spectra /
# restricted-weightings feature), whatever this machine has.
#
#   scripts/package-desktop.sh [--target TRIPLE] [--version V] [--out DIR]
#                              [--no-build]
#
# macOS signing, only when these are set (else the app is unsigned and
# macOS asks for "Open Anyway" in System Settings › Privacy & Security):
#   CANDELABRA_SIGN_ID   "Developer ID Application: Name (TEAMID)", in a keychain
# and for notarization, one of:
#   CANDELABRA_NOTARY_PROFILE  a `xcrun notarytool store-credentials` profile
#   APPLE_ID + APPLE_TEAM_ID + APPLE_APP_PASSWORD (an app-specific password)
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

TARGET=""
VERSION=""
OUT="$ROOT/target/desktop-release"
BUILD=true
while [[ $# -gt 0 ]]; do
    case "$1" in
        --target) TARGET="$2"; shift 2 ;;
        --version) VERSION="$2"; shift 2 ;;
        --out) OUT="$2"; shift 2 ;;
        --no-build) BUILD=false; shift ;;
        -h|--help) sed -n '2,26p' "$0"; exit 0 ;;
        *) echo "unknown option: $1" >&2; exit 2 ;;
    esac
done

# (Python: the same zip and checksum code on every runner)
PY="$(command -v python3 || command -v python)"
# (absolute: the archives are written from other folders)
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"

if [[ -z "$TARGET" ]]; then
    TARGET="$(rustc -vV | sed -n 's/^host: //p')"
fi
if [[ -z "$VERSION" ]]; then
    VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
fi
case "$TARGET" in
    *-apple-darwin) OS=macos ;;
    *-linux-*) OS=linux ;;
    *-windows-*) OS=windows ;;
    *) echo "no package for $TARGET" >&2; exit 2 ;;
esac
ARCH="${TARGET%%-*}"
[[ "$ARCH" == "aarch64" ]] && [[ "$OS" == "macos" ]] && ARCH=arm64
NAME="candelabra-$VERSION-$OS-$ARCH"
EXE="candelabra"
[[ "$OS" == "windows" ]] && EXE="candelabra.exe"

echo "▸ $NAME ($TARGET)"

if $BUILD; then
    cargo build --release -p candelabra-desktop --target "$TARGET"
fi
BIN="$(cargo metadata --format-version 1 --no-deps | "$PY" -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')/$TARGET/release/$EXE"
[[ -f "$BIN" ]] || { echo "no $BIN" >&2; exit 1; }

# the text recognition's files (git-ignored; fetched once)
OCR="$ROOT/crates/eulumdat-wasm/src/static/ocr"
if [[ ! -f "$OCR/det.onnx" || ! -f "$OCR/rec.onnx" || ! -f "$OCR/dict.txt" ]]; then
    "$PY" scripts/fetch-ocr-models.py
fi
OCR_FILES=(det.onnx rec.onnx dict.txt LICENSE-Apache-2.0.txt NOTICE.txt README.md)

STAGE="$OUT/stage/$NAME"
rm -rf "$STAGE"
mkdir -p "$STAGE" "$OUT"

copy_assets() { # <folder that gets assets/ocr>
    mkdir -p "$1/assets/ocr"
    for f in "${OCR_FILES[@]}"; do
        [[ -f "$OCR/$f" ]] && cp "$OCR/$f" "$1/assets/ocr/"
    done
    return 0
}

case "$OS" in
    macos)
        APP="$STAGE/Candelabra.app"
        mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
        cp "$BIN" "$APP/Contents/MacOS/candelabra"
        # (symbols out: 210 → 153 MB; before signing)
        strip -S -x "$APP/Contents/MacOS/candelabra"
        copy_assets "$APP/Contents/Resources"
        cp LICENSE "$APP/Contents/Resources/LICENSE.txt" 2>/dev/null || true
        # (the icon: scripts/make-icons.py)
        cp crates/candelabra-desktop/assets/Candelabra.icns "$APP/Contents/Resources/Candelabra.icns"
        cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>Candelabra</string>
    <key>CFBundleDisplayName</key><string>Candelabra</string>
    <key>CFBundleIdentifier</key><string>eu.trahe.candelabra.desktop</string>
    <key>CFBundleExecutable</key><string>candelabra</string>
    <key>CFBundleIconFile</key><string>Candelabra</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundleVersion</key><string>$VERSION</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.graphics-design</string>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
        if [[ -n "${CANDELABRA_SIGN_ID:-}" ]]; then
            echo "  signing with ${CANDELABRA_SIGN_ID}"
            codesign --force --options runtime --timestamp --sign "$CANDELABRA_SIGN_ID" "$APP"
            codesign --verify --strict --verbose=2 "$APP"
        else
            echo "  not signed (CANDELABRA_SIGN_ID unset): macOS will ask for \"Open Anyway\""
        fi
        ZIP="$OUT/$NAME.zip"
        rm -f "$ZIP"
        ditto -c -k --sequesterRsrc --keepParent "$APP" "$ZIP"
        if [[ -n "${CANDELABRA_SIGN_ID:-}" ]]; then
            NOTARY=()
            if [[ -n "${CANDELABRA_NOTARY_PROFILE:-}" ]]; then
                NOTARY=(--keychain-profile "$CANDELABRA_NOTARY_PROFILE")
            elif [[ -n "${APPLE_ID:-}" && -n "${APPLE_TEAM_ID:-}" && -n "${APPLE_APP_PASSWORD:-}" ]]; then
                NOTARY=(--apple-id "$APPLE_ID" --team-id "$APPLE_TEAM_ID" --password "$APPLE_APP_PASSWORD")
            fi
            if [[ ${#NOTARY[@]} -gt 0 ]]; then
                echo "  notarizing…"
                xcrun notarytool submit "$ZIP" "${NOTARY[@]}" --wait
                xcrun stapler staple "$APP"
                rm -f "$ZIP"
                ditto -c -k --sequesterRsrc --keepParent "$APP" "$ZIP"
            else
                echo "  signed, not notarized (no notary credentials)"
            fi
        fi
        PACKAGE="$ZIP"
        ;;
    linux)
        cp "$BIN" "$STAGE/candelabra"
        chmod +x "$STAGE/candelabra"
        strip "$STAGE/candelabra"
        copy_assets "$STAGE"
        cp LICENSE "$STAGE/LICENSE.txt" 2>/dev/null || true
        PACKAGE="$OUT/$NAME.tar.gz"
        tar -C "$OUT/stage" -czf "$PACKAGE" "$NAME"
        ;;
    windows)
        cp "$BIN" "$STAGE/candelabra.exe"
        copy_assets "$STAGE"
        cp LICENSE "$STAGE/LICENSE.txt" 2>/dev/null || true
        PACKAGE="$OUT/$NAME.zip"
        rm -f "$PACKAGE"
        (cd "$OUT/stage" && "$PY" -m zipfile -c "$PACKAGE" "$NAME")
        ;;
esac

"$PY" - "$PACKAGE" "$OUT/SHA256SUMS-$TARGET.txt" <<'SUMS'
import hashlib, os, sys
path, out = sys.argv[1], sys.argv[2]
h = hashlib.sha256()
with open(path, "rb") as f:
    for chunk in iter(lambda: f.read(1 << 20), b""):
        h.update(chunk)
with open(out, "w") as f:
    f.write(f"{h.hexdigest()}  {os.path.basename(path)}\n")
print(f"  {h.hexdigest()}  {os.path.basename(path)}")
SUMS
echo "✓ $PACKAGE ($(du -h "$PACKAGE" | cut -f1))"
