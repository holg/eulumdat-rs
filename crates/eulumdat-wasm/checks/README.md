# Browser checks of shared screens

The web renderer (`../src/screen`) and shell driven in a real browser: each
script opens a screen of `eulumdat-app`, uses it as a user does (mouse and
key input through the DevTools protocol, files through the page's own
inputs) and reads what the page shows. Most run twice: in process and with
`?wire=1`, where every event, patch and effect goes through JSON as it does
to a native renderer.

| Script | What it drives |
|---|---|
| `emergency.py` | the Interior designer's emergency lighting: the landing page's office (11 luminaires, every requirement of EN 1838 met), another standard with its places, the luminaire choices, a route and points by taps on the plan, the emergency view with its legend, the settings in the designer's link and back, the Light scene's hand-over; the planning alone in process and through JSON |
| `gallery.py` | every node kind of the protocol and every service of the shell (`?screen=gallery`) |
| `outdoor_site.py` | the Outdoor designer's site map and natural light: OpenStreetMap tiles under the plan from a link's site, style and opacity, the map dragged, a site typed and found on the globe (the globe's answer simulated), the dashboard's request for the map; a full-moon night and a noon next to the luminaires' results, a place picked; the fragments alone in process and through JSON |
| `picture.py` | a picked file, work beside the UI, a box dragged on a picture, the text recognition |
| `sensor_plan.py` | the designers' sensor planning: the Interior classroom (3 × 3 sensors, 98 %, 11 % saved), a grid of the planner's, no sensors, the settings in the designer's link and back; the Outdoor designer's sensor on every pole and its height; the planning alone in process and through JSON |
| `sensors.py` | the Sensors screen, alone and in the editor; its PDF report |
| `ifc_room.py` | the Interior designer takes a room from an IFC model: our sample model opened in the shared fragment, its room taken with outline, luminaire positions, their photometry and the exits (emergency points); taken again without the positions; a file that is no model; the fragment alone in process and through JSON |
| `intensity.py` | the intensity table: cells edited in place (in the editor through the app's shared state), 1 752 cells |
| `diagrams.py` | the luminaire's diagrams and its validation: the editor's tabs, the File menu's export, the dashboard's cards and zoom overlay |
| `compare.py` | the Compare tab: a second luminaire from the project, a file or a link; ten views; linked cuts; the report; the sensors' comparison beside it |
| `sensor_compare.py` | the Compare tab's sensor mode: a pair and its conditions from a link, five views, the room check, the report, a link to copy; a pair chosen on the dashboard; a file that joins the project |
| `daylight.py` | the Daylight & Sky tab: places (built in, typed, picked on the globe), the clock, six pictures, a night clicked in the month strip, the sky traced; its state in the address bar; alone in process and through JSON |
| `data.py` | the luminaire's data (the editor's Info tabs): fields typed, lamp sets added and removed, direct ratios; a spectrum stays through an edit; the BIM tab and its files |
| `spectral.py` | the Spectral tab: the spectrum's picture, metrics, colour quality and TM-30 hue values; the older weighting view offered in the screen's chooser; the File menu's export; a spectrum attached through the editor; a dashboard tile's request |
| `spectrum_lab.py` | the Spectrum Lab tab: the luminaire's own spectrum or a preset, both photometric observers, the spectral trace and its dark-sky report; a spectrum file attached through the editor, a chart handed to the digitizer; the preset in the address bar |
| `street.py` | the Street Design tab: the standard of a region and its questions (RP-8, EN 13201, CJJ 45), the geometry, the plan with failing cells marked, the checks, the optimizer (three cheapest, the trade-off chart: a layout pressed there is taken), the files and the PDF report, the observer comparison, the street in the Light scene and back; the standard in the address bar; alone in process and through JSON |
| `weighting.py` | spectral weighting of one source: built-in curves, a curve typed in (remarks on bad lines), curves saved in this browser (long ones too), a curve file, the PDF report, the header's photometric observer; the switch to "Compare sources"; the preset in the address bar |
| `weighting_compare.py` | "Compare sources": the references, the luminaire, the demo project's templates, a blackbody's temperature; filters (ideal, own edges, measured: typed and from a file); a spectrum typed in and kept in the project; files; the baseline; the table's order; CSV, the charts as SVG and PNG, the PDF report, the link; links that bring a comparison back (also older ones) |
| `interior.py` | the Interior designer as one shared screen (`interior`): its own controls (room, what is solved for, surfaces, loss factors), the five views (the 3D room turned by a drag), the link and back; the screen alone in process and through JSON. Its parts have their own checks: `interior_plan`, `sensor_plan`, `emergency`, `ifc_room`, `interior_observer`, `interior_exports` (all against the composed screen now) |
| `interior_exports.py` | what the Interior designer hands on, made by shared code: the design's report and the emergency lighting's own report (compiled by the browser's Typst, saved), the IFC model read back (room, 71 fixtures, exits), the Light scene's plan |
| `interior_observer.py` | the Interior designer's "Observer comparison" (the 10° observer's view of a design): gross and net scenario, whole-luminaire layouts, the settings in the designer's link, folded = nothing drawn, the 10° setting, a design that changes, a synthesized spectrum |
| `goniometer.py` | the virtual goniophotometer: the editor's luminaire traced in batches (paused, taken up, reset), covers and a transmittance curve, the traced spectrum's dose per zone, the traced files, the traced luminaire opened in the editor; the browser's GPU as second engine with its picture of a room; by itself (`?wasm=goniosim`): samples, a ray file in the luminaire's place, the TM-25 viewer's rays |
| `interior_plan.py` | the Interior plan: luminaires, sensors and emergency luminaires dragged; drawing tools; zoom |
| `light_panel.py` | the Light scene's panel inside the Light scene tab |
| `tm25_page.py` | the TM-25 viewer's page (`?wasm=tm25`): the shared panel reads the ray file, the rays drawn under it with WebGPU by the Light scene's engine (no Bevy bundle loaded); a sample, a picked file read by the page in slices, a drag that draws again, the analysis (quality, far field, cross sections, spectrum), the far field's files and the PDF report, the camera's luminance map, two channels mixed and opened, the kept rays to the goniometer, the far field as the editor's luminaire |
| `tm25_panel.py` | the TM-25 panel by itself (`?screen=tm25-panel`), reading ray files itself as on Android: the sample, its files, the luminance map from the direction set in the panel (its section stays open when the map arrives) |
| `scene3d_tab.py` | the 3D Scene tab: the shared panel `scene3d-panel` beside the Bevy viewer, its settings in the browser's storage for the bundle, the road scene and its sizes, the bundle loaded and drawing |

```bash
./scripts/build-wasm-split.sh        # once (the site in crates/eulumdat-wasm/dist)
./scripts/dev-web.sh                 # after a change (seconds)
python3 crates/eulumdat-wasm/checks/run.py            # all
python3 crates/eulumdat-wasm/checks/gallery.py --shots
```

`browser.py` is the helper (standard library only): a headless Chrome on a
port and a profile of its own with WebGPU on, the local site served when
nothing serves it. Pictures and logs go to `tmp/checks/` (not in git).
Needs Chrome (`CHROME=/path/to/chrome` when it is elsewhere); the text
recognition part of `picture.py` needs its files in `dist/app/ocr`
(`scripts/fetch-ocr-models.py`), and is left out without them.
