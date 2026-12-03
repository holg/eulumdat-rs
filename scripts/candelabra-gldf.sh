#!/usr/bin/env bash
# Candelabra's desktop app with gldf.icu's 3D variant viewer (gldf-bevy on
# Bevy 0.20). Local only: needs the gldf-rs checkout beside this one and
# .cargo/local-siblings.toml (template: .cargo/local-siblings.example.toml).
# Arguments go to the app: scripts/candelabra-gldf.sh product.gldf --screen gldf-3d
set -euo pipefail
cd "$(dirname "$0")/.."
[ -d ../gldf-rs/crates/gldf-bevy ] || { echo "needs ../gldf-rs (gldf-bevy on Bevy 0.20) beside this checkout" >&2; exit 1; }
[ -f .cargo/local-siblings.toml ] || { echo "needs .cargo/local-siblings.toml (template: .cargo/local-siblings.example.toml)" >&2; exit 1; }
# (the repository's target folder: the compiled dependencies are shared)
CARGO_TARGET_DIR="$PWD/target" exec cargo run --manifest-path local/candelabra-gldf/Cargo.toml \
    --bin candelabra-gldf -- "$@"
