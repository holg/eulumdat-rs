# Shared screens: where things stand

Written by `cargo test -p eulumdat-app --test parity` from the code (`PARITY=update` rewrites it; the test fails when it is stale). Do not edit by hand.

A tool's screen is written once (`crates/eulumdat-app/src/screens`) and drawn by one renderer per platform; protocol v1 is what crosses between them (`crates/eulumdat-app/tests/golden`).

## Screens written once (42)

| Route | Title | Nodes | Node kinds it uses | Engines |
|---|---|---:|---|---|
| `app-bar` | (a fragment: its host gives the title) | 9 | button, choice, screen, stack | – |
| `luminaire` | Luminaire | 5 | choice, file_pick, label, screen, stack | – |
| `luminaire-data` | Info | 2 | notice, screen | – |
| `bim` | TM-32-24 BIM Parameters | 2 | notice, screen | – |
| `diagrams` | Diagrams | 2 | notice, screen | – |
| `ppfd` | Greenhouse PPFD | 2 | notice, screen | – |
| `compare` | Compare | 2 | notice, screen | – |
| `validation` | Validation | 2 | notice, screen | – |
| `daylight-sky` | Daylight & Sky | 40 | button, choice, graphic, label, notice, number, screen, section, stack, text, value | – |
| `spectral` | Spectral Power Distribution | 2 | notice, screen | – |
| `weighting` | Weighted dose | 19 | button, choice, file_pick, label, notice, screen, section, stack, table, text, text_area | – |
| `spectrum-lab` | Spectrum Lab | 20 | button, choice, file_pick, label, notice, number, screen, section, stack, value | – |
| `goniometer` | Virtual Goniophotometer | 29 | button, choice, file_pick, label, progress, screen, section, split, stack, value | – |
| `street` | Street Lighting Designer | 34 | button, choice, label, number, screen, section, stack | – |
| `outdoor` | Outdoor Lighting Designer | 70 | button, choice, file_pick, graphic, label, notice, number, screen, section, split, stack, toggle | – |
| `light-scene-panel` | (a fragment: its host gives the title) | 48 | button, choice, label, number, screen, section, stack, text, toggle | – |
| `globe-panel` | 🌍 Globe | 11 | label, progress, screen, section, text, toggle | – |
| `skyglow-panel` | 🌌 Skyglow | 10 | choice, label, screen, section, table | – |
| `tm25-panel` | ✨ TM-25 ray files | 6 | button, label, screen, stack | – |
| `sensors` | Presence & motion sensors | 11 | button, choice, label, screen, split, stack, toggle | – |
| `sensor-compare` | Compare sensors | 11 | button, choice, file_pick, label, notice, screen, stack | – |
| `sensor-planning` | Presence sensors | 6 | button, choice, label, screen, section | – |
| `sensor-plan-results` | (a fragment: its host gives the title) | 1 | screen | – |
| `emergency-planning` | Emergency lighting | 4 | label, screen, section, toggle | – |
| `emergency-results` | (a fragment: its host gives the title) | 1 | screen | – |
| `ifc-room` | 🏢 Room from an IFC model | 4 | file_pick, label, screen, section | – |
| `natural-light` | ☀️🌙 Sun & moon | 4 | label, screen, section, toggle | – |
| `natural-light-results` | (a fragment: its host gives the title) | 1 | screen | – |
| `site-map` | 🗺 Site map | 8 | label, number, screen, section, stack, toggle | – |
| `interior` | Interior Lighting Designer | 52 | button, choice, file_pick, label, notice, number, screen, section, split, stack, toggle, value | – |
| `interior-plan` | Plan View | 16 | graphic, label, number, screen, stack, value | – |
| `floor` | (a fragment: its host gives the title) | 25 | button, choice, file_pick, graphic, label, number, screen, section, stack, text | – |
| `interior-observer` | Observer comparison | 8 | button, choice, label, number, screen, section, stack | – |
| `intensity-table` | Luminous Intensity (cd/klm) | 5 | button, label, screen, stack, table | – |
| `picture-colours` | Spectrum from a chart | 4 | file_pick, label, screen, stack | – |
| `chart-digitizer` | Spectrum from a chart | 3 | file_pick, label, screen | – |
| `quiz` | Photometric Knowledge Quiz | 11 | button, choice, label, number, screen, stack | – |
| `gallery` | Gallery | 42 | button, choice, file_pick, label, list, number, screen, section, split, stack, tabs, text, text_area, toggle, value | – |
| `welcome` | Candelabra | 303 | button, label, screen, section, stack, toggle | – |
| `overview` | Overview | 52 | button, card, label, screen, section, stack, table, value | – |
| `projects` | Projects on this device | 7 | button, file_pick, label, screen, stack, table | – |
| `project-editor` | ✎ Edit project… | 3 | button, label, screen | – |

(As each opens without a link. 20 of the protocol's 24 node kinds are used by them.)

## Renderers and shells

| | Web (Leptos) | SwiftUI | egui (desktop) |
|---|---|---|---|
| Code | `crates/eulumdat-wasm/src/screen` (renderer), `…/src/shell` | `swift/CandelabraKit/Sources/CandelabraUI` | `crates/candelabra-desktop` |
| The 24 node kinds | all: a `match` on the kind without a wildcard | all: a `switch` without default; the golden files are read with no kind unknown | all: a `match` on the kind without a wildcard |
| Tested by | `crates/eulumdat-wasm/checks` in a browser (real mouse and key input), in process and with `?wire=1` | `swift test` (the store against the real session; the golden files) | `cargo test -p candelabra-desktop` (real pointer and key input through the accessibility tree) |

Compose (Android) and ArkUI (HarmonyOS): not begun; they follow the same files.

### What each does for a screen's effects

| Effect | Web (Leptos) | SwiftUI | egui (desktop) |
|---|---|---|---|
| `open_file` | the browser's file dialog | the system's file importer | the system's file dialog |
| `read_file` | the picked `File` | the picked URL, inside its security scope | the file at the picked path |
| `fetch` | beside the app; any URL | the app's resources; any URL | the app's asset folders (nothing from the net) |
| `save_file` | a download | the system's file exporter | the system's save dialog |
| `share` | the share sheet; a download where files cannot be shared | the file exporter (a share sheet: not yet) | saved (a desktop shares a file by saving it) |
| `report` | Typst (wasm) in the browser, then a download | Typst in Rust (`makeReport`); where the PDF goes is the app's | Typst in Rust on a thread, then saved |
| `copy_text` | the clipboard | the pasteboard | the clipboard |
| `open_url` | a new tab | the system | the system's browser |
| `toast` | at the foot of the page | `.toasts(of:)` on what fills the window | at the foot of the window |
| `store` | localStorage, `eulumdat_<key>` | the app's defaults, `candelabra.kept.<key>` | `store.json` in the system's config folder |
| `navigate` | the page of one screen: another page. In the editor: not yet | the app (no app shell yet) | opens the screen |
| `set_link` | the address bar | the app (no app shell yet) | kept (no address bar) |
| `intent` | the host (the older view a fragment lives in) | the app | shown as a note (no host yet) |

### Engines of `viewport` nodes

| Engine | Web (Leptos) | SwiftUI | egui (desktop) |
|---|---|---|---|
| `light_scene` | the Light scene tab draws beside its panel (not yet through a `viewport` node) | a Metal layer drawn by Rust (`LightSceneSession`), hosted by the app's view | not yet |
| `bevy:*` | lazy bundles of their own pages (not yet through a `viewport` node) | `BevyView` in the app's view (tried with the TM-25 viewer) | not yet |

## Still to move: the web's older components

26 files, 19271 lines of Leptos views (`crates/eulumdat-app/tests/legacy_baseline.txt`; the ratchet lets the numbers only go down). The largest:

| File | Lines |
|---|---:|
| `eulumdat-wasm/src/components/app.rs` | 3276 |
| `eulumdat-wasm/src/components/floor_view.rs` | 2880 |
| `eulumdat-wasm/src/components/spd_digitize.rs` | 2587 |
| `eulumdat-wasm/src/components/rt_scene.rs` | 1755 |
| `eulumdat-wasm/src/components/dashboard.rs` | 1593 |
| `eulumdat-wasm/src/components/projects_ui.rs` | 1442 |
| `eulumdat-wasm/src/components/tm25_viewer.rs` | 871 |
| `eulumdat-wasm/src/components/bevy_scene.rs` | 640 |
| `eulumdat-wasm/src/components/project_editor.rs` | 526 |
| `eulumdat-wasm/src/components/skyglow_demo.rs` | 483 |
| `eulumdat-wasm/src/components/tm25_mix.rs` | 372 |
| `eulumdat-wasm/src/components/sensor_view.rs` | 351 |
| `eulumdat-wasm/src/components/ldc_digitize.rs` | 325 |
| `eulumdat-wasm-quiz/src/app.rs` | 270 |
| `eulumdat-wasm-quiz/src/quiz_view.rs` | 267 |
| `eulumdat-wasm/src/components/location_picker.rs` | 264 |
| `eulumdat-wasm-quiz/src/config_screen.rs` | 248 |
| `eulumdat-wasm/src/components/rt_viewer.rs` | 204 |
| `eulumdat-wasm/src/components/greenhouse_demo.rs` | 198 |
| `eulumdat-wasm-quiz/src/results_view.rs` | 159 |
| `eulumdat-wasm/src/i18n.rs` | 158 |
| `eulumdat-wasm/src/components/datasheet_view.rs` | 114 |
| `eulumdat-wasm-quiz/src/i18n.rs` | 111 |
| `eulumdat-wasm/src/components/observer_ui.rs` | 105 |
| `eulumdat-wasm/src/components/theme.rs` | 64 |
| 1 more | 8 |
