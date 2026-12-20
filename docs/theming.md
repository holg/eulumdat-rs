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

### Making a look: the theme editor

File › "Theme editor…" (or the link `app/#tab=theme`) makes the file:

- a ready-made look, or an accent, a ground, a font, the text size and the
  corners, with the contrast of the texts shown;
- "Every name of the theme": each name of the tables below as a field, by
  group (accent, page, text, status, diagrams, data colours, 3D views, font
  and corners), for the light and the dark appearance separately; the grey
  text in a field is the usual value, an empty field means the usual. "All"
  lists every name at once, "Find a name" narrows the list by a name or by
  what it is used for, each field says what its name colours, and a palette
  above the fields shows the value every listed name has now (● = set here);
- "How well every text reads": the contrast of each text colour on its
  ground (WCAG 2) for the appearance being edited, sixteen pairs from the
  page's text to the text on a 3D view;
- "Sample": buttons, a field, a slider, a switch, a choice, values in every
  tone, a diagram and notices, to look at while changing;
- "PDF reports": the colours, foot line, font and paper of
  `report-style.typ` (see below), saved as that file, with a one-page
  sample report to look at it;
- "Open a theme.css…": an existing theme file to go on with. The names it
  sets are taken into the fields; names the theme does not have are said and
  left out; its other rules (hooks, `@import`s, media queries) are kept as
  they are and written again.

The app wears every change at once and the editor writes the result as
`theme.css`, to save or to copy. The draft is kept in that browser only (it
is worn over the build's own `theme.css` until "Back to the usual look"); a
look for everyone is the saved file put beside the app.
`"tools": {"hide": ["theme-editor"]}` in `candelabra.config.json` takes the
menu entry away.

Looks of your own stand beside the ready-made ones when the config lists
them (`looks`: a name and a theme file each); `defaults.look` names the one
a visitor sees first. The editor's own settings are worn on top of the look
chosen, and its saved `theme.css` starts with an `@import` of that file.

Below it, where `products.suggest` names the calculation API, the File menu
has "API documentation (Swagger UI)…": the API's own page, to read and to
try its endpoints (`"api-docs"` in `tools.hide` takes it away).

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

### Pictures: diagrams, plans, charts

Every picture the app draws into the page wears the theme: its ground,
frames, grid lines, axes and texts take the `--diagram-…` names, whatever
colour the picture was drawn with (a white ground becomes `--diagram-bg`,
dark text `--diagram-text`, grey lines `--diagram-grid` / `--diagram-axis`).
White text lying on a colour stays white.

A colour that carries meaning stays as drawn: a curve, a category, a false
colour. Where a picture has few such colours (up to twelve: categories, not
a scale), each takes an optional name by its hue. None of them has a usual
value: set one, and every mark of that hue in every picture takes it; leave
it out, and each picture keeps its own shade.

| Name | Marks that are drawn in |
| --- | --- |
| `--data-red` | Red (hue 345°–15°) |
| `--data-orange` | Orange (15°–45°) |
| `--data-yellow` | Yellow (45°–70°) |
| `--data-green` | Green (70°–165°) |
| `--data-cyan` | Cyan (165°–200°) |
| `--data-blue` | Blue (200°–250°) |
| `--data-purple` | Purple (250°–290°) |
| `--data-pink` | Pink (290°–345°) |

Scales of false colours (illuminance maps, heat maps, spectra) keep their
colours: they are read against their legends. Saved pictures and the
diagrams inside PDF reports are drawn in their own light colours.

### Not themed by this file

- The 3D views (Light scene, 3D scene, Skyglow, greenhouse) draw their own
  pictures and the measured values inside them; the notes, buttons and
  panels laid over and round them take the `--view-…` names.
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
| `defaults.look` | The name of one of `looks`, worn until the user chooses another | `""` (the build's own look) |
| `defaults.sensors` | The presence sensor the designers plan with before the user chooses one: `"none"` = none (a link's `sensor=…` still wins) | `""` (the one at hand: the project's, in the Demo a demo sensor) |
| `tools` | Which tools the navigation offers | |
| `tools.only` | Only these routes, when not empty | `[]` |
| `tools.hide` | Not these routes | `[]` |
| `layout` | The page around the tools | |
| `layout.hide` | Parts of the page not shown: `header`, `file-line`, `drop-zone`, `tabs`, `sub-tabs`, `back` (see "The page around the tools") | `[]` |
| `overview` | The overview: its list of luminaires and what stands round it (see "The overview's list") | |
| `overview.layout` | The list layout a first visit starts with: `default`, `aec`, `alternative` or the name of one of `overview.layouts` | `""` (the first one offered) |
| `overview.hide_layouts` | Built-in layouts not offered: `default`, `aec`, `alternative` (all three: only your own) | `[]` |
| `overview.layouts` | Layouts of your own: `[{"name": "Ours", "columns": ["name", "cct", "power"], "diagrams": ["polar", "bug"]}]` | `[]` |
| `overview.hide` | Parts of the overview not shown: `guide`, `showcase`, `layout-switch`, `diagrams`, `sensors` | `[]` |
| `project_suffix` | The ending a saved project file gets, e.g. `".mysite.json"` (a project file is read whatever it is called) | `".candelabra.json"` |
| `report` | The PDF reports | |
| `looks` | Looks of your own to choose from: `[{"name": "Ours", "file": "themes/ours.css"}]`, each a theme file with the names of `theme.css`. The theme editor offers them by name | `[]` |
| `report.style` | A report style of your own, e.g. `"report-style.typ"` | `""` (built in) |
| `products` | A product database to pick luminaires from (the "Product database" tool) | none |
| `products.url` | Its address (a gldf-search index), e.g. `"https://gldf-search.de"`, or a path on the app's own site (`"/pimsearch"`); empty = no such tool | `""` |
| `products.title` | What the tool calls it | `""` (its address) |
| `products.suggest` | The calculation API's endpoint that suggests luminaires for a room (`…/api/v1/catalogs/<id>/suggest`); with it the Interior designer offers "Luminaires for this room" | `""` (not offered) |

Routes of the tools: `overview`, `projects`, `luminaire`, `luminaire-data`,
`intensity-table`, `diagrams`, `validation`, `bim`, `gldf`, `gldf-3d-panel`,
`l3d`, `compare`, `sensor-compare`, `spectral`, `weighting`, `ppfd`,
`spectrum-lab`, `goniometer`, `daylight-sky`, `interior`, `outdoor`,
`street`, `sensors`, `light-scene`, `scene3d`, `chart-digitizer`,
`lisp-console`, `quiz`, `greenhouse`, `skyglow`, `tm25`, `globe`, `welcome`.

Two names in `tools.hide` are menus, not tools, for a site that loads and
keeps the work itself: `file-menu` takes the header's File menu away (About
stays, as a button of its own), `project-menu` the header's Project menu
and the overview's project bar. Files can still be dropped on the app.

### Site settings: the editor of this file

File › "Site settings…" (or the link `app/#tab=admin`, which opens whatever
the settings hide) edits every key of this file with controls and writes
the file. Each change is checked as the file would be read and tried out at
once, in that browser only, until "Back to the site's own settings"; for
everyone the saved file is put beside the app. `"tools": {"hide":
["admin"]}` takes the menu entry away.

The page reads `candelabra.config.json`. To give the file another name, the
page names it: `<meta name="candelabra-config" content=".mysite.json">` in
`index.html`.

### The overview's list

The list of luminaires on the overview has layouts to choose from. Three are
built in (`default`, `aec`, `alternative`); `overview.layouts` adds any
number of your own, each with a name, its columns and the diagrams under the
list, both in the order written:

| Columns | `name`, `cct`, `power`, `lumens`, `lor`, `bug`, `cri`, `beam`, `optics`, `modules` |
| --- | --- |
| Diagrams | `polar`, `cartesian`, `beam`, `3d`, `heatmap`, `cone`, `vh`, `isolux`, `isolux-bands`, `iso-view`, `isocandela`, `bug`, `lcs` |

`overview.hide_layouts` leaves built-in ones out, `overview.layout` is the
one a first visit starts with (the user's later choice is kept), and
`overview.hide` takes parts of the overview away: the guide, the showcase of
the tools, the switch between the layouts, the diagrams, the sensors.

### The page around the tools

`layout.hide` leaves parts of the page out, for a site that shows the app
inside a page of its own:

| Part | What it is |
| --- | --- |
| `header` | The top panel: name, File and Project menus, appearance, units, observer, language |
| `file-line` | The line under it naming the file in work |
| `drop-zone` | The box that says files can be dropped (a file dropped anywhere on the app is still taken) |
| `tabs` | The row of the tools' tabs |
| `sub-tabs` | The second row: a tool's own views |
| `back` | The button back to the overview |

One tool by itself, with the header's settings kept: name it as `start` and
leave the navigation out. The tool's own buttons still lead on (the
designers' "Open in the Light scene" and the way back from there).

```json
{
  "start": "interior",
  "layout": { "hide": ["file-line", "drop-zone", "tabs", "back"] }
}
```

A link can leave out more for one visit, with the same names:
`app/?hide=header,tabs,back#interior?preset=2`. Like hidden tools this is
what is shown, not access control.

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
- After a change of the tokens copy the stylesheet up to `tokens:end` into
  `crates/eulumdat-app/data/theme_tokens.css` (the theme editor's list; a
  test says when it is stale).
- A new picture needs nothing: what is drawn into the page wears the theme
  (`eulumdat_app::picture_theme`). A colour drawn by other means (a canvas,
  an inline style of a host page) is named through a token, with the usual
  value as its fallback.
- `python3 crates/eulumdat-wasm/checks/theme_sweep.py` wears a loud theme
  on every page in both appearances and fails for any text, ground, line
  or accent that keeps a built-in colour. Run it after work on a screen's
  looks; `--usual` takes pictures of the usual look to compare.

## Checking a deployed site

`python3 crates/eulumdat-wasm/checks/run.py --deployed` with the site in
the environment (`CHECK_SITE=https://host/path`, or
`https://user:password@host/path` behind a login; the login is given to
that site only) reads the site as its visitors get it and changes nothing
there:

- its `candelabra.config.json` holds only keys the app knows, its
  `theme.css` only names of the theme (a misspelt one is silently without
  effect), the looks, report style and logo they name are there;
- the app starts without a complaint in the console, under the site's name,
  wearing the colours of its theme, without what the config leaves out;
- every tool the navigation offers opens;
- every colour of every page comes from the theme (the sweep above, with
  its loud theme put before the checks' own browser only).

`scripts/build-wasm-split.sh deploy` runs it after the upload when
`[deploy] check_site` (or `DEPLOY_CHECK_SITE`) names the site.
