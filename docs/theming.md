# A look of your own, without the code

A build of Candelabra is a folder of files. Three of them are yours to edit
or replace; they keep their names from build to build, and nothing in them
has to be redone when the app gains tools:

| File (in the app's folder) | What it decides |
| --- | --- |
| `theme.css` | Colours, fonts and corners of the app |
| `candelabra.config.json` | Name, logo, first-visit values, which tools are offered |
| `report-style.typ` | The look of every PDF report |

The contract below is version 1. A name listed here keeps its meaning; new
names may be added. A test (`crates/eulumdat-app/tests/theming.rs`) fails
our build when the app's stylesheet names a colour that is not a token, when
a token or config key is missing from this page, or when the files shipped
beside a build are not the usual values.

The three files are read by the web build. The desktop and mobile apps
use the usual values for now.

Serve these three files uncompressed and without long caching. Our build
writes no `.br` copy of `theme.css`; if your server makes its own, renew it
after an edit.

## 1. `theme.css`: colours, fonts, corners

The app's stylesheet names every colour, font and corner it uses at its top
and uses only those names below. `theme.css` is loaded after it, so a value
set there wins. Colours are set per appearance (`.theme-light`,
`.theme-dark`), the rest once (`:root`):

```css
:root {
    --font-family: "Inter", sans-serif;
    --radius-large: 2px;
}
.theme-light {
    --primary-color: #0a7d4b;
    --primary-hover: #086a40;
    --tab-active: #0a7d4b;
}
.theme-dark {
    --primary-color: #4fd39a;
    --primary-hover: #33c486;
    --tab-active: #4fd39a;
}
```

A web font is loaded by an `@import` or `@font-face` at the top of the same
file. Check text contrast after changing colours: ours meet WCAG AA (4.5 : 1).

### Colours (per appearance)

| Name | Used for | Light | Dark |
| --- | --- | --- | --- |
| `--primary-color` | Buttons, links, the active control | `#2563eb` | `#60a5fa` |
| `--primary-hover` | The same under the pointer | `#1d4ed8` | `#3b82f6` |
| `--secondary-color` | Second-rank buttons | `#475569` | `#94a3b8` |
| `--success-color` | Met, passed | `#16a34a` | `#4ade80` |
| `--warning-color` | Warnings | `#d97706` | `#fbbf24` |
| `--error-color` | Errors, failed checks | `#dc2626` | `#f87171` |
| `--background` | The page | `#f8fafc` | `#0f172a` |
| `--surface` | Panels, cards, fields | `#ffffff` | `#1e293b` |
| `--surface-elevated` | Menus, hovered rows, what lies on a surface | `#ffffff` | `#334155` |
| `--border` | Lines round and between things | `#e2e8f0` | `#475569` |
| `--text-primary` | Text | `#1e293b` | `#f1f5f9` |
| `--text-secondary` | Labels, second-rank text | `#475569` | `#cbd5e1` |
| `--text-muted` | Hints, placeholders | `#64748b` | `#94a3b8` |
| `--tab-active` | The tab shown | `#2563eb` | `#60a5fa` |
| `--tab-inactive` | The other tabs | `#64748b` | `#94a3b8` |
| `--diagram-bg` | A diagram's ground | `#ffffff` | `#1a1a2e` |
| `--diagram-surface` | Its plot area | `#fafafa` | `#16213e` |
| `--diagram-legend-bg` | Its legend box | `rgba(255, 255, 255, 0.95)` | `rgba(22, 33, 62, 0.95)` |
| `--diagram-grid` | Grid lines | `#e0e0e0` | `#404060` |
| `--diagram-grid-minor` | Fine grid lines | `#f0f0f0` | `#2a2a4a` |
| `--diagram-axis` | Axes | `#c0c0c0` | `#606080` |
| `--diagram-text` | Diagram text | `#333333` | `#e0e0e0` |
| `--diagram-text-secondary` | Axis labels | `#666666` | `#bebebe` |
| `--diagram-text-muted` | Fine print | `#999999` | `#808080` |
| `--diagram-c0` | Curve of C0–C180 | `#ef4444` | `#f87171` |
| `--diagram-c90` | Curve of C90–C270 | `#3b82f6` | `#60a5fa` |
| `--diagram-c45` | Curve of C45–C225 | `#22c55e` | `#4ade80` |
| `--diagram-c135` | Curve of C135–C315 | `#f97316` | `#fb923c` |
| `--diagram-c0-fill` | Area under C0–C180 | `rgba(239, 68, 68, 0.15)` | `rgba(248, 113, 113, 0.2)` |
| `--diagram-c90-fill` | Area under C90–C270 | `rgba(59, 130, 246, 0.2)` | `rgba(96, 165, 250, 0.25)` |
| `--diagram-c45-fill` | Area under C45–C225 | `rgba(34, 197, 94, 0.15)` | `rgba(74, 222, 128, 0.2)` |
| `--diagram-c135-fill` | Area under C135–C315 | `rgba(249, 115, 22, 0.15)` | `rgba(251, 146, 60, 0.2)` |
| `--diagram-forward` | Forward light (BUG / LCS) | `#22c55e` | `#62c58a` |
| `--diagram-back` | Back light | `#3b82f6` | `#42b4ff` |
| `--diagram-uplight` | Uplight | `#ef4444` | `#f87171` |
| `--rating-good` | Rating: good | `#22c55e` | `#4ade80` |
| `--rating-ok` | Rating: acceptable | `#eab308` | `#facc15` |
| `--rating-warn` | Rating: poor | `#f97316` | `#fb923c` |
| `--rating-bad` | Rating: bad | `#ef4444` | `#f87171` |
| `--rating-bg-good` | Its ground: good | `#dcfce7` | `#166534` |
| `--rating-bg-ok` | acceptable | `#fef9c3` | `#854d0e` |
| `--rating-bg-warn` | poor | `#ffedd5` | `#9a3412` |
| `--rating-bg-bad` | bad | `#fee2e2` | `#991b1b` |
| `--zone-fill-good` | Zone fill: fine | `#ecfdf5` | `#14532d` |
| `--zone-fill-warn` | Zone fill: warning | `#fef3c7` | `#78350f` |
| `--zone-fill-danger` | Zone fill: over the limit | `#fee2e2` | `#7f1d1d` |
| `--on-primary` | Text on the primary colour | `#ffffff` | `#ffffff` |
| `--primary-tint` | A faint wash of the primary colour (a drop area) | `color-mix(in srgb, var(--primary-color) 5%, transparent)` | `color-mix(in srgb, var(--primary-color) 5%, transparent)` |
| `--focus-ring` | The ring round a focused field | `color-mix(in srgb, var(--primary-color) 20%, transparent)` | `color-mix(in srgb, var(--primary-color) 20%, transparent)` |
| `--scrim` | Behind a dialog | `rgba(0, 0, 0, 0.5)` | `rgba(0, 0, 0, 0.5)` |
| `--shadow-small` | Shadow of a panel | `0 1px 3px rgba(0, 0, 0, 0.1)` | `0 1px 3px rgba(0, 0, 0, 0.1)` |
| `--shadow-medium` | Shadow of a menu or note | `0 6px 24px rgba(0, 0, 0, 0.18)` | `0 6px 24px rgba(0, 0, 0, 0.18)` |
| `--shadow-large` | Shadow of a dialog | `0 25px 50px -12px rgba(0, 0, 0, 0.25)` | `0 25px 50px -12px rgba(0, 0, 0, 0.25)` |
| `--handle-border` | Edge of a thing dragged on a plan | `rgba(15, 23, 42, 0.8)` | `rgba(15, 23, 42, 0.8)` |
| `--mark-color` | Ring round the one held or chosen | `#f59e0b` | `#f59e0b` |

`--primary-tint` and `--focus-ring` are made from `--primary-color`; they
follow it unless set.

The `--diagram-…`, `--rating-…` and `--zone-fill-…` names colour the
diagrams drawn in the page. Saved pictures (SVG, PNG) and the pictures in
PDF reports are drawn on white with the light values built into the app, not
with these.

### Fonts, corners, pictures (once)

| Name | Used for | Value |
| --- | --- | --- |
| `--font-family` | Every text | `-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif` |
| `--font-mono` | Code, tables of numbers, editors | `ui-monospace, "SF Mono", Menlo, Consolas, monospace` |
| `--font-size` | The size every text size is a multiple of (100% = the browser's) | `100%` |
| `--radius-small` | Corners of chips and small buttons | `4px` |
| `--radius-medium` | Corners of fields and buttons | `6px` |
| `--radius-large` | Corners of panels and cards | `8px` |
| `--radius-xlarge` | Corners of large boxes | `10px` |
| `--radius-dialog` | Corners of dialogs | `12px` |
| `--view-background` | Behind a 3D picture or the globe | `#0d0f14` |
| `--view-chrome` | A bar over such a picture | `#0c1220` |
| `--view-border` | Lines on it | `rgba(140, 170, 220, 0.3)` |
| `--view-text` | Text on it | `#ffffff` |
| `--view-text-muted` | Second-rank text on it | `#aaaaaa` |
| `--view-overlay` | A note laid over a picture | `rgba(0, 0, 0, 0.6)` |
| `--view-overlay-strong` | A whole-picture overlay (loading, start) | `rgba(0, 0, 0, 0.8)` |
| `--view-accent` | The button on such an overlay | `#2a78d6` |
| `--view-error` | An error on it | `#e66767` |

### Not themed by this file

- The 3D views (Light scene, 3D scene, Skyglow, greenhouse) draw their own
  pictures and the notes inside them; only what lies round them takes the
  `--view-…` names.
- The landing page (`../index.html`) is a page of its own. It loads
  `app/theme.css` too and uses `--primary-color`, `--background`,
  `--surface`, `--border`, `--text-primary`, `--text-secondary` and
  `--font-family` from it; replace the page for anything more.
- Spacing and the layout of screens.

## 2. Hooks: one thing restyled or hidden

For what the tokens do not reach, the app's markup has names that stay:

| Selector | What it is |
| --- | --- |
| `.theme-light`, `.theme-dark` | The appearance in use, on the app's outermost element |
| `.brand-link`, `.brand-logo` | The product's name and logo in the header |
| `[data-tool="<route>"]` | A tab of the tool with that route (see the config's `tools`) |
| `[data-tab="<id>"]` | A sub-tab, by the id its links use (`#tab=<id>`) |
| `[data-screen="<route>"]` | The root of a tool's screen |
| `[data-node="<id>"]` | One control or output of a screen, by its id |
| `[data-kind="<kind>"]`, `.ui-<kind>` | Every node of a kind: `button`, `slider`, `table`, `card`, `graphic`, … |

Example: `[data-screen="interior"] [data-node="export/ifc"] { display: none; }`.
Node ids are the ones our browser checks use (`crates/eulumdat-wasm/checks/`);
an id can change when a screen is reworked, so prefer tokens and the config.

## 3. `candelabra.config.json`: name, logo, tools

Read once when the app starts. A key left out keeps its usual value; a key
the app does not know, or a value it cannot use, is reported in the
browser's console and the usual values are used. The file shipped with a
build holds every key at its usual value.

| Key | Meaning | Usual value |
| --- | --- | --- |
| `version` | The format of this file | `1` |
| `name` | The product's name: header, page title, and every text of the app that names it | `"Candelabra"` |
| `logo` | A picture before the name (an address as the page loads it, e.g. `logo.svg` beside the app); height via `.brand-logo` | `""` (none) |
| `home` | Where the name in the header leads | `"../"`; `""` = no link |
| `site` | The app's address, for links copied to share (outside a browser) | `"https://candelabra.eu/app/"` |
| `start` | The tool a visit opens that asks for nothing, by its route | `""` (the overview) |
| `defaults` | What a first visit starts with; the user's later choice is kept and wins | |
| `defaults.language` | `en`, `de`, `fr`, `es`, `it`, `ru`, `pt-BR`, `zh` | `""` (the browser's) |
| `defaults.units` | `si` or `imperial` | `""` (SI) |
| `defaults.theme` | `light` or `dark` | `""` (the system's) |
| `tools` | Which tools the navigation offers | |
| `tools.only` | Only these routes, when not empty | `[]` |
| `tools.hide` | Not these routes | `[]` |
| `report` | The PDF reports | |
| `report.style` | A report style of your own, e.g. `"report-style.typ"` | `""` (built in) |

Routes of the tools: `overview`, `projects`, `luminaire`, `luminaire-data`,
`intensity-table`, `diagrams`, `validation`, `bim`, `gldf`, `gldf-3d-panel`,
`l3d`, `compare`, `sensor-compare`, `spectral`, `weighting`, `ppfd`,
`spectrum-lab`, `goniometer`, `daylight-sky`, `interior`, `outdoor`,
`street`, `sensors`, `light-scene`, `scene3d`, `chart-digitizer`,
`lisp-console`, `quiz`, `greenhouse`, `skyglow`, `tm25`, `globe`, `welcome`.

A hidden tool is left out of the tab bar, the overview and the catalogue. A
link that names it still opens it: hiding is navigation, not access control.

The About box, the credit line of reports ("Generated with …"; your
report style's `style-footer` replaces it), the credits of data and
libraries, and the licence notices keep our wording under any name.

```json
{
  "name": "ACME Light",
  "logo": "logo.svg",
  "home": "https://acme.example/",
  "start": "interior",
  "defaults": { "units": "imperial" },
  "tools": { "hide": ["quiz", "skyglow", "lisp-console"] },
  "report": { "style": "report-style.typ" }
}
```

## 4. `report-style.typ`: the PDF reports

Every report is Typst source that starts with one style file and then calls
its `report` function once; the content follows. The file built into the
app is shipped beside the build as `report-style.typ`. To use your own, edit
that copy and name it in the config (`report.style`).

The values at its top cover the usual wishes:

| Name | Meaning |
| --- | --- |
| `style-accent` | Links and marked values |
| `style-muted` | Page headers, foot lines, captions |
| `style-note` | Small print under tables and pictures |
| `style-rule`, `style-rule-strong` | Table lines |
| `style-panel`, `style-panel-edge` | Fill and edge of boxes and table heads |
| `style-footer` | A foot line for every report; `none` keeps each report's own |
| `style-font` | A font for every report; `none` keeps each report's own |
| `style-paper` | Another paper, e.g. `"us-letter"`; `none` keeps A4 |
| `style-logo` | Shown at the top right of the first page; `none` shows nothing |

For anything else change `report` itself: it gets each report's title,
page header, foot line, margins and numbering and sets up the page.

A style file must define `style-accent`, `style-muted`, `style-note`,
`style-rule`, `style-rule-strong`, `style-panel`, `style-panel-edge` and
`report`; the app refuses a file that lacks one and says so in the console.
A file that Typst cannot compile makes the report fail with its message.

A logo has to be inside the file, since a report is compiled in the browser
without access to other files:
`#let style-logo = image(bytes("<svg …>…</svg>"), height: 9mm)`. Fonts are
those the browser's Typst has; name one it lacks and Typst falls back.

What the style does not reach: the wording and order of a report's
content, and the colours inside its diagrams.

## For us: keeping it whole

- A new colour in `styles.css` is a token above `tokens:end` with a line in
  the tables here, used as `var(--…)`.
- A new config key is a field of `eulumdat_app::config::Config` with a row
  here; then `cargo run -p eulumdat-app --example default_config >
  crates/eulumdat-wasm/src/static/candelabra.config.json`.
- A new report starts with `eulumdat::report_style::Head { … }.preamble()`
  and uses the `style-…` names for greys; after a change of
  `crates/eulumdat/data/report-style.typ` copy it to
  `crates/eulumdat-wasm/src/static/`.
