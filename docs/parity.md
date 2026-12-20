# Shared screens: where things stand

Written by `cargo test -p eulumdat-app --test parity` from the code (`PARITY=update` rewrites it; the test fails when it is stale). Do not edit by hand.

A tool's screen is written once (`crates/eulumdat-app/src/screens`) and drawn by one renderer per platform; protocol v1 is what crosses between them (`crates/eulumdat-app/tests/golden`).

## Screens written once (47)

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
| `weighting` | Weighted dose | 20 | button, choice, file_pick, label, notice, screen, section, stack, table, text, text_area | – |
| `spectrum-lab` | Spectrum Lab | 20 | button, choice, file_pick, label, notice, number, screen, section, stack, value | – |
| `goniometer` | Virtual Goniophotometer | 29 | button, choice, file_pick, label, progress, screen, section, split, stack, value | – |
| `street` | Street Lighting Designer | 34 | button, choice, label, number, screen, section, stack | – |
| `outdoor` | Outdoor Lighting Designer | 70 | button, choice, file_pick, graphic, label, notice, number, screen, section, split, stack, toggle | – |
| `light-scene-panel` | (a fragment: its host gives the title) | 48 | button, choice, label, number, screen, section, stack, text, toggle | – |
| `globe-panel` | 🌍 Globe | 11 | label, progress, screen, section, text, toggle | – |
| `skyglow-panel` | 🌌 Skyglow | 10 | choice, label, screen, section, table | – |
| `tm25-panel` | ✨ TM-25 ray files | 10 | button, file_pick, label, screen, section, stack | – |
| `scene3d-panel` | (a fragment: its host gives the title) | 10 | choice, label, number, screen, toggle | – |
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
| `products` | 🗄 Product database | 2 | notice, screen | – |
| `theme-editor` | 🖌 Theme editor | 80 | button, choice, file_pick, graphic, label, notice, number, screen, section, stack, table, text, toggle, value | – |
| `admin` | ⚙ Site settings | 54 | button, choice, file_pick, label, list, screen, section, stack, text, toggle | – |
| `quiz` | Photometric Knowledge Quiz | 11 | button, choice, label, number, screen, stack | – |
| `gallery` | Gallery | 42 | button, choice, file_pick, label, list, number, screen, section, split, stack, tabs, text, text_area, toggle, value | – |
| `welcome` | Candelabra | 303 | button, label, screen, section, stack, toggle | – |
| `overview` | Overview | 63 | button, card, choice, label, screen, section, stack, table, value | – |
| `pro` | ⭐ Candelabra Pro | 16 | button, label, screen, section, stack, value | – |
| `projects` | Projects on this device | 7 | button, file_pick, label, screen, stack, table | – |
| `project-editor` | ✎ Edit project… | 3 | button, label, screen | – |

(As each opens without a link. 20 of the protocol's 24 node kinds are used by them.)

## Renderers and shells

| | Web (Leptos) | SwiftUI | egui (desktop) | Compose (Android) | ArkUI (HarmonyOS) |
|---|---|---|---|---|---|
| Code | `crates/eulumdat-wasm/src/screen` (renderer), `…/src/shell` | `swift/CandelabraKit/Sources/CandelabraUI` | `crates/candelabra-desktop` | `EulumdatAndroid/app/src/main/java/eu/trahe/candelabra/ui` | `EulumdatHarmonyOS/Eulumdat/entry/src/main/ets/candelabra` (renderer, shell); `…/cpp/candelabra_napi.cpp` over the C surface `cnd_*` |
| The 24 node kinds | all: a `match` on the kind without a wildcard | all: a `switch` without default; the golden files are read with no kind unknown | all: a `match` on the kind without a wildcard | all: a `when` on the kind with no other branch; the golden files are read with no kind unknown | all: one branch per kind in `NodeView`; the ArkTS compiler checks the types |
| Tested by | `crates/eulumdat-wasm/checks` in a browser (real mouse and key input), in process and with `?wire=1` | `swift test` (the store against the real session; the golden files) | `cargo test -p candelabra-desktop` (real pointer and key input through the accessibility tree) | `./gradlew testDebugUnitTest` (the golden files); `EulumdatAndroid/checks` drive the app with adb | `scripts/build-harmonyos.sh` (compiled; not yet run on a device) |

ArkUI (HarmonyOS) is compiled, not yet run on a device.

### What each does for a screen's effects

| Effect | Web (Leptos) | SwiftUI | egui (desktop) | Compose (Android) | ArkUI (HarmonyOS) |
|---|---|---|---|---|---|
| `open_file` | the browser's file dialog | the system's file importer | the system's file dialog | the system's document picker | the system's document picker |
| `read_file` | the picked `File` | the picked URL, inside its security scope | the file at the picked path, handed over open (a stream: `Screen::stream`) | the picked content URI, handed over as an open file descriptor (`give_fd`; its bytes where the provider has none) | the picked document URI |
| `fetch` | beside the app; any URL | the app's resources; any URL | the app's asset folders (nothing from the net) | the APK's assets (nothing from the net) | the app's raw files (nothing from the net) |
| `save_file` | a download | the system's file exporter | the system's save dialog | the system's create-document dialog (an SVG picture as PNG when asked) | the system's save dialog (an SVG picture as PNG when asked) |
| `share` | the share sheet; a download where files cannot be shared | the file exporter (a share sheet: not yet) | saved (a desktop shares a file by saving it) | the share sheet, through the app's file provider | saved (a share sheet: not yet) |
| `report` | Typst (wasm) in the browser, then a download | Typst in Rust (`makeReport`); where the PDF goes is the app's | Typst in Rust on a thread, then saved | Typst in Rust (`startReport`), then the create-document dialog | Typst in Rust on a worker thread (`cnd_report`), then the save dialog |
| `copy_text` | the clipboard | the pasteboard | the clipboard | the clipboard | the pasteboard |
| `open_url` | a new tab | the system | the system's browser | the system | the system (`openLink`) |
| `toast` | at the foot of the page | `.toasts(of:)` on what fills the window | at the foot of the window | a system toast | a system toast |
| `store` | localStorage, `eulumdat_<key>` | the app's defaults, `candelabra.kept.<key>` | `store.json` in the system's config folder | the app's shared preferences, `candelabra.kept` | the app's preferences, `candelabra.kept` |
| `navigate` | the page of one screen: another page. In the editor: the tool's tab, else its own page (`?screen=`), the web's demo pages | the app shell (`AppShell`): the tool's screen | opens the screen | opens the screen (Back returns) | opens the screen (Back returns) |
| `set_link` | the address bar | not kept (no address bar) | kept (no address bar) | not kept (no address bar) | not kept (no address bar) |
| `intent` | the host (the older view a fragment lives in) | the app: appearance, language, menus, the Light scene's, the globe's and the Bevy tools' hand-overs | the app: appearance, language, the Light scene's, the globe's and the Bevy tools' hand-overs | the app: appearance, language, the Light scene's and the globe's hand-overs | the app: appearance, language |

### Engines of `viewport` nodes

| Engine | Web (Leptos) | SwiftUI | egui (desktop) | Compose (Android) | ArkUI (HarmonyOS) |
|---|---|---|---|---|---|
| `light_scene` | the Light scene tab draws beside its panel; the TM-25 page's rays with the same engine (`eulumdat_rt::rays`, WebGPU) under the shared panel (not yet through a `viewport` node) | a Metal layer drawn by Rust (`LightSceneSession`), a tool of the shell on the Mac, iPhone and iPad (frames on a thread of their own there); the TM-25 rays the same way (`RaySession`) (not yet through a `viewport` node) | a texture on the app's own wgpu device, a tool of the shell; the TM-25 rays the same way (`eulumdat_rt::rays`), drawn when something changed (not yet through a `viewport` node) | a SurfaceView drawn by Rust (`LightSceneSession` on Vulkan or GL), a tool of the shell; the TM-25 rays the same way (`RaySession`) (not yet through a `viewport` node) | not yet |
| `bevy:*` | lazy bundles: the 3D Scene tab, the Skyglow and greenhouse pages; the 3D scene with its shared panel (not yet through a `viewport` node) | `BevyView` in the app's view (Mac, iPhone, iPad): Skyglow, 3D scene (the greenhouse demo hosted but not offered: it draws nothing natively yet) | a second window of the app's event loop: Skyglow, 3D scene (GLDF 3D in the local build; the greenhouse demo hosted but not offered: it draws nothing natively yet) | not yet | not yet; the TM-25 panel reads ray files itself there (`tm25-panel`, no 3D view of the rays) |

## Still to move: the web's older components

None. Every Leptos view of the web is the renderer of shared screens (`crates/eulumdat-wasm/src/screen`) or the web's shell (`crates/eulumdat-wasm/src/shell`: its chrome and the hosts of its engines); the ratchet (`crates/eulumdat-app/tests/legacy_ratchet.rs`) keeps it so.
