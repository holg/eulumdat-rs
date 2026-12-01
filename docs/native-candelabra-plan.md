# Native Candelabra: iOS, macOS, Windows, Linux, HarmonyOS (plan, 2026-11-30)

**Status:** proposed. **Supersedes** `native-modernization.md` (2026-06-23),
whose key decision — "3D = Bevy WASM in a WebView, never native Bevy" — no
longer holds (see *What changed*).

**Goal:** Candelabra as native apps on iOS, macOS, Windows, Linux and
HarmonyOS, built on the same Rust crates the web app compiles to wasm, and a
scanned room from RoomPlan (iPhone / Mac / RoomPlan Studio) opening in it in
one step.

---

## Where we are (checked 2026-11-30)

**The logic is already native-capable; the UI is not.**

| Layer | Today | Native? |
|---|---|---|
| Core maths: `eulumdat` (67k lines: zonal, emergency, street, area, radiosity, scene3d, sensors, standards), `eulumdat-scene` (engine-free tracer), `eulumdat-rt` (wgpu 29), `eulumdat-ifc`, `eulumdat-daylight`, `eulumdat-typst` | crates | ✅ compile natively |
| Web UI: `eulumdat-wasm` components (64 files, 45.6k lines Leptos) | wasm only | ❌ per-platform UI work |
| Project model `*.candelabra.json` (`eulumdat-wasm/src/projects.rs`, 988 lines) | inside the web crate, mixed with IndexedDB | ❌ must move out |
| Interior link codec (`zonal_params_to_hash`, `parse/encode_shape`, `parse/encode_positions` in `zonal_designer.rs`; `link_query` in `zonal_emergency.rs` / `zonal_sensors.rs`) and IFC-room → designer mapping (`on_ifc_room`, `nearest_on_outline`, `facing_from_walls`) | inside Leptos components | ❌ must move out |
| `eulumdat-ffi` (UniFFI 0.28): ATLA, diagrams, validation, compare, BIM, batch, sensors | Swift / Kotlin / Python | ✅ but **no designer, scene, IFC, daylight, report** |
| `eulumdat-harmonyos-ffi` (966 lines hand-written C) + `eulumdat_napi.cpp` (950 lines hand-written NAPI) | HarmonyOS | ✅ works, legacy surface, every function written twice by hand |

Native apps today (photometry viewer/editor only, no designers):
- `EulumdatApp/` SwiftUI iOS + macOS, ~16k lines, `eu.trahe.eulumdat`, IAP
  (`StoreManager.swift`), QuickLook extension. Reference app.
- `EulumdatHarmonyOS/Eulumdat/` — the shipping UI is **ArkTS**
  (`ets/pages/Index.ets`) → C++ NAPI → Rust `.so` for
  `aarch64-unknown-linux-ohos`. `cangjie/ui/` is empty; `src/*.cj` is a
  stale second tree.
- `crates/eulumdat-egui` — eframe 0.29 desktop viewer, 3.8k lines.
- `crates/eulumdat-windows-preview` — Explorer preview handler.
- `EulumdatAndroid/` — Compose, 5.7k lines, stale (not in this plan's
  target list, but gets the same lib for free).

## What changed since the June plan

1. **The Bevy fork is retired.** The shadow-field PRs landed in Bevy 0.19;
   `eulumdat-bevy` uses published Bevy (`crates/eulumdat-bevy/Cargo.toml`).
2. **Native Bevy embedding is proven** in the RoomPlan Mac app: bimifc-bevy
   behind a C API (`create_bevy_app` / `enter_frame` / `resize_surface`) on a
   `CAMetalLayer`, with the known traps solved (`#[used]` anchor table so the
   linker keeps the symbols, no `WinitPlugin`, `app.finish()/cleanup()`,
   `catch_unwind` on every entry point, header copied into the
   xcframework). See RoomPlan memory *one-viewer-bimifc-bevy*.
3. **The Light scene needs no engine at all:**
   `eulumdat_rt::lightscene::SceneRenderer::new(device, target_format)`
   renders into any wgpu texture → a host-owned surface works on Metal,
   DX12, Vulkan.
4. **Native Bevy + egui desktop is proven** on Windows / Linux / macOS by
   RoomPlan Studio (`RoomPlanExampleApp/web/studio`).
5. **IFC room import exists** (`eulumdat-ifc`, 2026-11-10) and reads
   RoomPlan exports (verified below).

---

## Architecture

```
            ┌──────────────── one Rust core (native + wasm) ────────────────┐
            │ eulumdat · eulumdat-scene · eulumdat-rt · eulumdat-ifc ·      │
            │ eulumdat-daylight · eulumdat-typst                            │
            │ NEW candelabra-core: project model, designer state + solve,   │
            │     link codec, IFC room → design, report entry points        │
            └───────┬───────────────┬───────────────┬───────────────┬───────┘
                    │               │               │               │
              Leptos (wasm)   UniFFI (eulumdat-ffi)  direct Rust    JSON C ABI (candelabra-capi)
                    │          Swift  │  Kotlin      │                     │
                 Web app    iOS/macOS  Android   Win/Linux egui      HarmonyOS ArkTS (NAPI)
                            SwiftUI    (free)    (eulumdat-egui)
                    3D: WebGPU     3D: SceneRenderer on a host surface (Metal / DX12 / Vulkan / XComponent)
```

### Decisions (proposed)

1. **`candelabra-core`** (new headless crate, no `web_sys`): everything a
   designer *is* without its pixels. The web app consumes it too, so web
   and native never drift. Storage is a trait (`ProjectStore`): IndexedDB on
   the web, files on native.
2. **One link format everywhere.** The `#interior?l=…&w=…&h=…&shape=…&sus=…&lfix=…&emp=…`
   share link becomes the cross-app room contract: decoded by the same Rust
   function in web, iOS, macOS, Windows, Linux, HarmonyOS; **encoded** by
   the same function in RoomPlan. Golden-link tests keep old links working.
3. **IFC4 is the rich hand-off** (room + luminaires + photometry). No third
   format; `.candelabra.json` stays the project file.
4. **Bindings:** UniFFI for Swift/Kotlin (typed). For HarmonyOS a
   **coarse JSON command ABI** (`cdl_new`, `cdl_call(handle, cmd, json) →
   json`, `cdl_bytes` for SVG/PDF, `cdl_free`, …): ~6 C functions forever, so
   a new feature needs no new C, C++ or ArkTS glue — this removes the
   June plan's top risk (hand-maintained parallel surface). TS types for
   ArkTS can be generated from the serde structs (`ts-rs`), checked against
   ArkTS strict mode.
5. **UI per platform, scoped:** SwiftUI on Apple (App Store product, IAP,
   QuickLook), egui on Windows/Linux, ArkTS on HarmonyOS. Native release 1
   carries the room workflow only (below); the other web tools follow when
   the pattern is proven.
6. **3D natively:** Light scene via `SceneRenderer` on a host surface first
   (engine-free, small). The Bevy luminaire viewer natively is optional
   later (macOS proven, iOS unproven). SVG stays the fallback everywhere.
   WebView-with-wasm only as a HarmonyOS fallback if the native surface
   spike fails.

### Native release 1 scope

Photometry viewer/editor (exists) **+** Interior designer (zonal), emergency
(EN 1838 points/exits), room from IFC / link / RoomPlan, Light scene, PDF
report. Later: street, area/outdoor, sensors, daylight / melanopic,
digitizers, TM-25, goniosim, quiz.

---

## Room hand-off: RoomPlan → Candelabra

Verified 2026-11-30: RoomPlan IFC4 exports (4 real iCloud scans + the
house / office / apartment / demo-building samples, written by
`roomplan-core`) parse in `eulumdat_ifc::Building`: outlines, m², heights,
storeys (−2.6 … 5.8 m), doors, windows, room names; a placed GLDF
luminaire arrives in the right room **with** photometry.

| From | To | Quick (geometry) | Rich (with photometry) |
|---|---|---|---|
| RoomPlan iPhone / Mac | Candelabra iOS / macOS | "Open in Candelabra" → universal link `https://candelabra.eu/app/#interior?…` (app if installed, else Safari) | share sheet / AirDrop / drag: `.ifc` (Candelabra declares the document type) |
| RoomPlan Studio (Win/Linux/macOS) | Candelabra desktop | `candelabra://` + same link | temp `.ifc` → launch with file |
| any | Candelabra HarmonyOS | App Linking (same https link) | file picker / Huawei Share `.ifc` |
| any | Candelabra web | link | file (exists) |

**One encoder:** RoomPlan already generates the IFC; parse it in-process
with `eulumdat-ifc` → `Building::plan(room)` → `candelabra-core` link
encoder. File and link are then the same data by construction (and the
IFC round trip is already tested). Needs `eulumdat-ifc` + `candelabra-core`
in RoomPlan's `bimifc-ffi` (it already links `eulumdat`) and in
`roomplan-core`.

---

## Phases

### Phase 0 — `candelabra-core` (eulumdat-rs)
- New crate; move in: `projects.rs` model + `*.candelabra.json`
  import/export (IndexedDB behind `ProjectStore`), Interior / emergency /
  sensors link codec, IFC-room → design mapping, a serde `InteriorDesign`
  state + `solve(design, photometry) → ZonalResult`.
- `serde` on `eulumdat_ifc::RoomPlan` (feature-gated).
- `eulumdat-wasm` switches to it; components keep only view code.
- **Done when:** golden links (landing-page demos + saved test links) decode
  → same state → re-encode byte-identical; web unchanged in the browser
  checks.

### Phase 1 — native lib + bindings
- `eulumdat-ffi`: `candelabra` module (open/save project, link
  decode/encode, IFC → storeys/rooms → design, solve, plan/result SVG via
  `eulumdat::zonal::svg`, PDF via `eulumdat-typst`).
- `candelabra-capi` (JSON ABI) for HarmonyOS; `eulumdat-harmonyos-ffi` and
  the NAPI shim shrink to the new surface (legacy calls kept until the
  ArkTS app no longer uses them).
- Builds: xcframework (iOS, iOS sim, macOS), `aarch64-unknown-linux-ohos`
  (+ `x86_64-unknown-linux-ohos` for the emulator), Win/Linux plain cargo,
  Android via the existing script.
- **Done when:** a Swift test and an ArkTS smoke test decode one golden link
  and print the same Ē / U₀ / count as the web.

### Phase 2 — Apple vertical slice (iOS + macOS)
- EulumdatApp: "Interior" section (room source: IFC / link / project /
  manual → luminaire = current document → results SVG + numbers → PDF).
  App name "Candelabra" (bundle id stays `eu.trahe.eulumdat`: updates and
  purchases keep working).
- Receivers: document types `.ifc`, `.candelabra.json`; Associated Domains
  for `candelabra.eu` (`/app/*` in the AASA; the fragment passes through to
  the app) + `candelabra://`.
- RoomPlan: "Open in Candelabra" (saved-rooms menu, Mac app) = link;
  "Send room with luminaires" = IFC4 file.
- **Done when:** scan on iPhone → one tap → Candelabra shows the scan's
  outline / height / luminaire positions; the same link in Safari gives the
  same numbers.

### Phase 3 — native Light scene
- Small C API in the bimifc-bevy embed style (create / frame / resize /
  set_scene_json / destroy; anchor table; `catch_unwind`; header in the
  xcframework). macOS `NSView` + display link, iOS `UIView` +
  `CADisplayLink`, both on `CAMetalLayer`.
- Optional later: `eulumdat-bevy` luminaire viewer natively.
- **Done when:** the interior sample traces natively within the web's
  tolerance (same probe values ± noise).

### Phase 4 — Windows + Linux
- Grow `eulumdat-egui` (eframe 0.29 → current, wgpu backend) into the
  desktop app: same screens as Phase 2, Light scene through an `egui_wgpu`
  paint callback with the same `SceneRenderer`; `candelabra-core` as a plain
  dependency (no FFI).
- File associations `.ifc` `.candelabra.json` `.ldt` `.ies`; `candelabra://`
  (Windows installer registry / MSIX, Linux `.desktop` `MimeType` +
  `x-scheme-handler/candelabra`). Preview handler stays.
- RoomPlan Studio: "Open in Candelabra".
- **Done when:** Studio → Candelabra desktop on Windows and Linux with the
  same numbers as the Apple slice.

### Phase 5 — HarmonyOS
- ArkTS app on `candelabra-capi`; Interior screen in ArkUI, SVG output.
- Room in: file open / Huawei Share (`module.json5` skills for `.ifc`,
  `.candelabra.json`), App Linking for `candelabra.eu`.
- **Spike first:** XComponent → native window → wgpu Vulkan surface for the
  Light scene (raw-window-handle has an OpenHarmony handle; wgpu support
  must be confirmed on a device). Fallback: ArkWeb with the wasm Light
  scene, else SVG only.
- Relevant to the China plan (`docs/china-compliance-plan.md`).

### Phase 6 — back to RoomPlan
- Candelabra's designed luminaires → RoomPlan AR preview: RoomPlan imports
  Candelabra's IFC (`IfcLightFixture` + LDT) into `_luminaires.json`
  (additive; saved scans untouched).

---

## Fixes to do first (found while verifying the hand-off)

1. **IFC2X3 luminaires are dropped** by `eulumdat-ifc` (it reads
   `IfcLightFixture`; RoomPlan's 2X3 writes `IfcFlowTerminal` +
   `IfcLightFixtureType`). Read the 2X3 pattern too. (IFC4 is RoomPlan's
   default.)
2. **`roomplan-core` luminaire heights** ignore the scan's floor: phone
   placements are ARKit-world y (floor ≈ −1.4 m), `PlacedLuminaire::mount_y`
   assumes floor = 0 → a ceiling luminaire in a 2.64 m room exported at
   1.16 m. The iOS bridge subtracts `floorY`; the Rust core cannot. Derive
   the floor from `_capturedroom.json` where present; additive field only.
3. **Single-room scans: every door counts as an exit** in Candelabra (door
   into one room only). Default "exits" off for files carrying
   `Pset_RoomPlanScan`.

## Risks
- UI is the real cost (45k lines of web UI do not port); keep release 1
  scoped to the room workflow.
- HarmonyOS wgpu surface unproven → spike before committing to native 3D
  there.
- iOS Bevy embed unproven (macOS is) → Light scene first, it needs no Bevy.
- Two binding layers (UniFFI + JSON ABI) must stay thin wrappers over
  `candelabra-core`; no logic in either.

## Open decisions (Holger)
1. Native app name "Candelabra" (bundle id unchanged)?
2. Room hand-off free, or behind the RoomPlan IFC purchase? (The link can
   be generated without exposing IFC export.)
3. HarmonyOS: ArkTS only (the shipping UI) and drop the Cangjie trees?
4. Android: keep on the shared lib (near-free) or freeze?
