#!/usr/bin/env bash
# Fast rebuild of the web app only (the Leptos editor), for development.
#
# Profile `web-dev` and `--cfg erase_components` (Leptos 0.8: components are
# type-erased, the app compiles in seconds instead of more than a minute),
# then wasm-bindgen, and the result is written over the app's files in the
# served folder (crates/eulumdat-wasm/dist/app). The Bevy bundles, loaders
# and index.html stay as the last full build left them.
#
#   scripts/dev-web.sh             build and put in place
#   scripts/dev-web.sh --release   the same with the release profile
#
# One full ./scripts/build-wasm-split.sh must have run before. A dev build
# must never be deployed: this script drops the full build's cache entry for
# the editor, so the next full build (and every deploy) rebuilds it.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APP="$ROOT/crates/eulumdat-wasm/dist/app"
[[ -f "$APP/index.html" ]] || { echo "no full build yet: run ./scripts/build-wasm-split.sh once"; exit 1; }

PROFILE="web-dev"
[[ "${1:-}" == "--release" ]] && PROFILE="release"
TARGET_DIR="$(cd "$ROOT" && cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"

FEATURES="benchmark,ifc-export,vendor-spectra"
[[ -d "$ROOT/crates/eulumdat-spectrum/data/weighting-restricted" ]] && FEATURES="$FEATURES,restricted-weightings"
[[ -d "$ROOT/crates/eulumdat-wasm-templates/templates-restricted" ]] && FEATURES="$FEATURES,vendor-templates"

cd "$ROOT"
# added to the wasm32 flags of .cargo/config.toml
export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="--cfg erase_components"
START=$(date +%s)
cargo build --profile "$PROFILE" --target wasm32-unknown-unknown -p eulumdat-wasm --bin eulumdat-wasm --features "$FEATURES"

OUT="${TARGET_DIR:?}/dev-web-bindgen"
rm -rf "${OUT:?}"
"$("$ROOT/scripts/wasm-bindgen-cli.sh")" --target web --no-typescript --out-dir "$OUT" --out-name eulumdat-wasm \
  "$TARGET_DIR/wasm32-unknown-unknown/$PROFILE/eulumdat-wasm.wasm"

# the file names index.html asks for (hashes of the last full build)
JS="$(grep -o 'eulumdat-wasm-[0-9a-f]*\.js' "$APP/index.html" | head -1)"
WASM="$(grep -o 'eulumdat-wasm-[0-9a-f]*_bg\.wasm' "$APP/index.html" | head -1)"
CSS="$(grep -o 'styles-[0-9a-f]*\.css' "$APP/index.html" | head -1)"
[[ -n "$JS" && -n "$WASM" ]] || { echo "index.html names no app bundle"; exit 1; }
cp "$OUT/eulumdat-wasm.js" "$APP/$JS"
cp "$OUT/eulumdat-wasm_bg.wasm" "$APP/$WASM"
[[ -d "$OUT/snippets" ]] && cp -R "$OUT/snippets" "$APP/"
cp "$ROOT/crates/eulumdat-wasm/src/static/styles.css" "$APP/styles.css"
[[ -n "$CSS" ]] && cp "$ROOT/crates/eulumdat-wasm/src/static/styles.css" "$APP/$CSS"
# the files a build's owner edits beside it (docs/theming.md): put there
# when the last full build is older than they are, never written over
for f in theme.css candelabra.config.json report-style.typ favicon.svg; do
  [[ -f "$APP/$f" ]] || cp "$ROOT/crates/eulumdat-wasm/src/static/$f" "$APP/$f"
done
# the page pins the bundle of the full build by integrity hashes (without
# this the browser refuses the replaced files: a blank page), and the file
# names stay: stamp the URLs so nothing compiled from the old content is reused
python3 "$ROOT/scripts/dev-web-unpin.py" "$APP/index.html" "$(date +%s)"
# stale pre-compressed copies would win on servers that prefer them
rm -f "${APP:?}/${JS:?}.br" "${APP:?}/${WASM:?}.br" "${APP:?}/styles.css.br" "${APP:?}/index.html.br"
[[ -n "$CSS" ]] && rm -f "${APP:?}/${CSS:?}.br"

# the next full build must rebuild the editor
CACHE="$ROOT/target/.wasm-build-cache"
if [[ -f "$CACHE" ]]; then
  grep -v '^leptos=' "$CACHE" > "$CACHE.tmp" || true
  mv "$CACHE.tmp" "$CACHE"
fi
SIZE=$(($(stat -f%z "$APP/$WASM" 2>/dev/null || stat -c%s "$APP/$WASM") / 1048576))
echo "✓ web app ($PROFILE, ${SIZE} MB wasm) in $(( $(date +%s) - START )) s → $APP"
