# Shared screens: protocol v1

A tool's screen is written once, in shared Rust (`crates/eulumdat-app`), and
drawn by one renderer per platform: Leptos on the web, SwiftUI, egui; later
Compose and ArkUI. This page is what a renderer and its shell must do. It
describes what crosses between a screen and them; the screens themselves are
described in `crates/eulumdat-app/src/ui` (how to write one) and
`…/src/screens`.

- Version: `eulumdat_app::ui::PROTOCOL` = 1.
- The wire form, as files: `crates/eulumdat-app/tests/golden/gallery.snapshot.json`
  (every node kind) and `gallery.script.json` (24 events with the patch and
  the effects each gets). A test keeps them equal to what the code says.
- Where each renderer stands: `docs/parity.md` (written by a test).
- The screen to build a renderer against: `gallery` (every node kind, every
  event, every effect, wired).

Everything is JSON. Fields with their default value are left out (an empty
text, `false`, an empty list); a renderer reads what it knows and ignores
the rest. Rust renderers (web, egui) use the Rust types directly; the web's
`?wire=1` sends everything through JSON all the same.

## A session

A running screen is a session. Its renderer:

1. opens it by route with the environment and a link (`key=value&…`, the
   state to open in);
2. takes the first tree (`snapshot`);
3. sends events (`dispatch`) and applies the answer of each;
4. asks for what changed by itself when it is told so (`poll` /
   `take_changes`, after the observer's `changed`): work beside the UI, a
   host in Rust;
5. gives bytes it was asked for (`give`);
6. fetches resources nodes name (`resource`, `rasterize`).

The native bridge (`crates/eulumdat-app-ffi/src/screens.rs`, uniffi):

| Call | |
|---|---|
| `open_screen(route, env_json, link) -> ScreenSession` | `screen_routes()` lists the routes |
| `snapshot() -> reply` | the whole tree |
| `dispatch(event_json) -> reply` | may be called from any thread; calls are answered in order |
| `take_changes() -> reply` | what changed since the last reply (after `changed()` of the observer) |
| `give(name, bytes) -> reply` | the answer to `read_file` / `fetch` |
| `give_fd(name, fd, size) -> reply` | the answer to `read_file` as an open file descriptor (unix; the session reads and closes it): Android `ParcelFileDescriptor.detachFd()`, Apple a `dup()` |
| `set_env(env_json) -> reply` | another language or appearance |
| `resource(id) -> {mime, text, bytes, width, height}` | |
| `rasterize(id, width, height, ink) -> RGBA` | an SVG resource as pixels; text in `currentColor` gets `ink` |
| `start_report(typst) -> Job`, `report_done(ok, error) -> reply` | the `report` effect |
| `working() -> bool`, `link() -> text`, `set_observer(observer)` | |

A reply is `{"patch": Patch, "effects": [Effect, …]}`.

### The environment

```json
{"lang": "de", "dark": true, "compact": false, "decimal_comma": true,
 "today": "2026-12-02", "caps": ["place_picker"], "stored": {"ocr_auto": "1"}}
```

`today` is the device's local date (shared code has no clock). `caps` names
what the platform offers a screen. `stored` holds the small values the app
kept between runs (see the `store` effect); it is read when the screen
opens, a later `set_env` leaves it alone.

## The tree

A screen is a flat table of nodes addressed by id; a parent lists its
children's ids. A patch carries whole nodes.

```json
{"rev": 412, "ack": 97, "root": "root",
 "changed": [{"id": "room/length", "k": "number", "label": "Length",
              "p": {"value": 12.5, "text": "12.5", "min": 2, "max": 50, "step": 0.5, "unit": "m"}}],
 "removed": ["room/old"]}
```

- `rev`: the screen's revision after the patch. `ack`: the highest event
  `seq` this tree has seen.
- Apply: nodes that are new first, then changed ones, then `removed`. A
  snapshot is the patch from nothing.
- A node's view depends on its own node only. Ids are stable (a control
  keeps its element while its node changes); in lists they come from the
  items' keys, never from positions.

### A node

| Field | |
|---|---|
| `id` | its address |
| `k` | its kind (below) |
| `p` | the kind's own properties |
| `c` | children, by id, in order |
| `label` | the control's label, a section's title |
| `help` | a longer explanation (tooltip, accessibility hint) |
| `enabled` | default true; a node that is off is shown, dimmed, and takes no input |
| `tone` | `normal`, `muted`, `accent`, `good`, `warning`, `error` |
| `facts` | texts for tests and automation (the web writes them as `data-*`) |
| `hook` | a name for styles and older checks (the web: a class) |

### The 24 kinds

Layout:

| `k` | `p` | |
|---|---|---|
| `screen` | `title`, `actions` [Action], `accept` [text] | the root. `actions`: toolbar buttons (`press` with `item` = the action's id). `accept`: the files it takes when dropped (extensions with their dot, media types, `image/*`); they come as `file` events on the root |
| `split` | – | children: side, main. How they share a narrow screen is the renderer's |
| `section` | `collapsible`, `open`, `start_open` | a titled group. `open` given: the screen keeps the state (`open` event); else the renderer does, starting with `start_open` |
| `stack` | `axis` (`column`, `row`, `grid`), `min_column`, `wrap`, `tight` | a `grid` has as many columns of at least `min_column` points as fit. Its cells are a form: a `number` field, a `text` or a menu `choice` in a cell shows its name over its field, the field as wide as the cell (beside it, a long name leaves no room for the value); a `row` inside ends that |
| `tabs` | `value`, `options` [Opt] | children: the chosen tab's content. `change` with the tab's key |
| `list` | `empty` | children are its items; `empty` shows when there are none |
| `divider` | – | |

Controls:

| `k` | `p` | |
|---|---|---|
| `number` | `value`, `text`, `min`, `max`, `step`, `unit`, `widget` (`field`, `slider`, `stepper`), `live`, `error` | show `text` (formatted by the screen), never format `value`. A field sends what was typed as text; a slider / stepper sends a number |
| `choice` | `value`, `values`, `options` [Opt], `widget` (`menu`, `segmented`, `radio`, `chips`), `multi` | `multi`: `values` and a list in `change` |
| `toggle` | `value`, `widget` (`check`, `switch`) | |
| `text` | `value`, `input` (`plain`, `search`, `date`), `placeholder`, `live`, `debounce_ms`, `error` | |
| `text_area` | `text`, `mono`, `rows`, `diagnostics` [{`line` (from 1), `level`, `message`}], `debounce_ms`, `placeholder` | |
| `button` | `title`, `icon`, `style` (`default`, `primary`, `danger`, `link`, `plain`), `confirm`, `menu` [Opt] | `confirm`: ask with this text first (a second press within a few seconds). `menu`: `press` with `item` |
| `file_pick` | `title`, `accept`, `multiple`, `source` (`files`, `photos`, `camera`) | each picked file: a `file` event. `source` is a wish (a renderer without a camera offers files) |

Output:

| `k` | `p` | |
|---|---|---|
| `label` | `text`, `style` (`body`, `title`, `heading`, `caption`, `mono`) | |
| `value` | `text`, `unit`, `detail`, `style` (`row`, `card`, `big`) | a named result; the name is `label` |
| `notice` | `text`, `actions` | its colour from `tone`; `label` is its title |
| `progress` | `fraction` (none: it cannot say), `text`, `cancellable` | `cancellable`: a stop button (`press`) |
| `table` | `columns` [{`key`, `title`, `align`, `sortable`, `editable`, `numeric`}], `rows` [{`key`, `cells` [text], `tone`}], `sort`, `descending`, `selectable`, `selection`, `empty` | draw the rows in sight only; write changed cells in place (a cell being typed in is never rebuilt) |
| `card` | `title`, `subtitle`, `icon`, `badge`, `menu`, `picture` (a resource), `picture_kind` (`svg`, `image`) | a tile to press; a picture is drawn whole over the text in a 16:9 box of the card's width (an SVG at the pixels shown, in the theme's ink) |
| `document` | `name`, `mime`, `resource` | a file to preview, save or share |

Graphics and overlays:

| `k` | `p` | |
|---|---|---|
| `graphic` | `world` [x, y, w, h], `base`, `base_kind` (`svg`, `image`), `overlay` [op], `camera` (`none`, `zoom`, `pan_zoom`), `wheel`, `claims` (`none`, `tap`, `drag`, `all`), `cursor`, `alt`, `height` | see below |
| `viewport` | `engine`, `overlay` | a view drawn by an engine of its own (`light_scene`, `bevy:<app>`); the renderer hosts it, its input goes to the engine |
| `dialog` | `presentation` (`sheet`, `modal`, `popover`), `dismissable`, `actions` | over the screen; children are its content. Closed by the user: `dismiss` |

`Opt` = {`key`, `label`, `group`, `icon`, `color`, `enabled`} (an option of a
choice, a tab, a menu item; `color`: a swatch; `group`: in a menu, options
that follow each other with the same group stand under its name). `Action` =
{`id`, `title`, `icon`, `enabled`, `style`}. A menu button that is not
`enabled` cannot be opened.

## Events

```json
{"seq": 98, "node": "room/length", "e": "change", "value": "12,5"}
```

`seq` counts the renderer's events from 1. Every answer says in `ack` how
far the screen has seen them.

| `e` | Fields | From |
|---|---|---|
| `change` | `value` (bool, number, text or a list of texts), `phase` (`commit` (default), `live`) | a control |
| `press` | `item` | a button, a card, a progress line's stop; `item`: a menu item's key, an action's id |
| `open` | `open` | a section whose `open` the screen keeps |
| `select` | `keys` | table rows picked |
| `sort` | `column`, `descending` | a table heading |
| `cell` | `row`, `column`, `value` | a table cell left, or Enter in it (never while typing) |
| `pointer` | `phase`, `x`, `y`, `px_per_unit`, `button`, `mods` | a graphic's empty space, in its world |
| `handle` | `handle`, `phase`, `x`, `y` | a handle of a graphic |
| `camera` | `world` [x, y, w, h], `px_per_unit` | a graphic with `pan_zoom`: where its camera stands |
| `file` | `token`, `name`, `size` | a file picked or dropped; the screen asks for its bytes by the token |
| `dismiss` | – | a dialog closed by the user |
| `data` | `name`, `data` | from the shell to the screen itself (`report`: `{"ok": true}`) |

Pointer and handle phases: `down`, `move`, `up`, `tap`, `double_tap`,
`cancel`. `mods`: bit 0 shift, 1 ctrl / cmd, 2 alt.

### Editing

- **A control shows the user's own input while they are at it**: while it
  has the focus, while a slider is held, while an input method composes, and
  while an event of it is not yet answered (`sent seq > ack`). Then it shows
  the node again.
- `live` on a slider: `change` with `phase: "live"` while it is dragged, a
  `commit` when it is let go. `live` on a text: `change` after
  `debounce_ms` without typing; else when the field is left or Enter is
  pressed. Text that waits is sent before any other event.
- A number field sends the typed text. The screen answers with `value`,
  `text` (as it writes the number) and, when it could not take the text,
  `error`, with `text` = what was typed: the field stays, marked.
- Renderers never format or parse numbers; the screen knows the language,
  the decimal comma and the units.
- While a handle is dragged the newest position may replace one that still
  waits to be sent; nothing else overtakes anything.

## Resources

Big data is not in the tree: a node names a resource, `{"id": …, "rev": …}`
(`rev` has at most 53 bits). The renderer fetches it and fetches it again
when `rev` is another.

| A resource is | `mime` | |
|---|---|---|
| text | `image/svg+xml`, `text/plain` … | an SVG draws its text and lines in `currentColor`: the renderer supplies the theme's ink (the web through CSS, others through `rasterize(…, ink)`) |
| a file's bytes | `image/png`, `application/pdf` … | |
| pixels | `image/x-rgba` | `width` × `height` straight RGBA |

## The `graphic` node

A picture in a world of its own (`world`, y down) with things drawn over it.

- `base` fills the world: an SVG (made into pixels at the size shown, finer
  when the camera is close) or a picture file (`base_kind: "image"`).
  An SVG base may name pictures by `https://` address (the site map's
  OpenStreetMap tiles under the Outdoor designer's plan). A browser fetches
  them itself; a native renderer asks the app's fetcher
  (`candelabra_globe::remote`: only the map styles' tile servers, two at a
  time, with the app's name), leaves a tile out until it came and draws
  the picture again then (`remote::generation`, the bridge's
  `remote_generation()`).
- `overlay` is drawn over it, in order, each op `{"op": …}`:

| `op` | Fields |
|---|---|
| `path` | `points` [[x, y]], `closed`, `stroke`, `fill`, `width`, `width_in` (`world`, `px`), `dash` |
| `circle` | `at`, `r`, `r_in` (`world`, `px`), `stroke`, `fill` |
| `text` | `at`, `text`, `size` (px), `align` (`start`, `center`, `end`), `color` |
| `image` | `rect` [x, y, w, h], `resource` or `url`, `opacity` |
| `handle` | `id`, `at`, `r` (px), `label`, `color`, `draggable`, `active` |

- Colours: `#rrggbb` or `#rrggbbaa`; empty = the renderer's default (its
  text colour for strokes, its accent for handles). `#00000000`: a handle
  that is only a ring.
- **"The base is what stays while something moves."** A screen puts what
  the user moves into handles, so a drag changes no resource.
- Handles are hit-tested by the renderer, by distance: within
  `max(r + 6, 10)` px for a mouse, `max(r + 6, 22)` for a finger; the
  nearest wins. A drag keeps the grip (the handle does not jump under the
  pointer) and sends `handle` events `down`, `move` …, `up` with the
  handle's place in the world; a press without a move is a `tap`. While it
  is held the renderer draws it under the pointer, the screen's answer
  moves everything else.
- `claims` says what empty space sends: `tap` (taps and double taps), `drag`
  (`pointer` `down` / `move` / `up`: the screen draws something), `all`.
- `camera`: `zoom` and `pan_zoom` let the user zoom (a pinch, ctrl / ⌘ +
  wheel, buttons; the plain wheel too when `wheel` is set, else it scrolls
  the page) and move the zoomed picture by dragging empty space, unless
  the screen claims drags. The camera stays inside the world. With
  `pan_zoom` the screen is told (`camera`). The zoom buttons lie over a
  corner of the picture: where there is a pointer they are drawn only
  while it is on the picture or the picture is zoomed (a picture one only
  looks at is not covered); with touch they are always drawn.
- `height`: the height in points to aim for (0: from the width and the
  world's shape). `cursor`: the pointer to show (`crosshair` …), where
  there is one.

## Effects

What a screen asks its shell to do. `{"fx": …}`:

| `fx` | Fields | |
|---|---|---|
| `open_file` | `node`, `accept`, `multiple` | the file dialog; the files come as `file` events on `node` |
| `read_file` | `token` | give the picked file's bytes: `give("file:<token>", bytes)`; a native shell may give it open instead (`give_fd`, or `Session::give_stream` in Rust), so a screen that reads big files in pieces (`Screen::stream`: ray files of gigabytes) never has them in memory; other screens get it read whole |
| `fetch` | `id`, `url` | give the bytes: `give(id, bytes)`. A `url` without a scheme (`ocr/det.onnx`) is one of the app's own files: beside the app on the web, among a native app's assets |
| `save_file` | `name`, `mime`, `resource` | save / download the resource as a file of type `mime`. When `mime` is `image/png` and the resource is a picture drawn as SVG, the shell saves the picture drawn (twice its size), not the SVG's text (the web also for `image/jpeg`) |
| `share` | `name`, `mime`, `resource` | the system's share sheet; where there is none, save |
| `report` | `name`, `typst` | make a PDF from the Typst source in the resource `typst`, let the user have it as `name`, then tell the screen: `data` `report` with `{"ok": true}` or `{"ok": false, "error": …}` |
| `copy_text` | `text` | the clipboard |
| `open_url` | `url` | the system's browser |
| `toast` | `text`, `tone` | a passing message |
| `store` | `key`, `value` (none: forget it) | keep a value between runs (a setting, a draft, a list of saved curves); it is in `stored` of the environment the next time a screen opens, whatever its length. A shell that shares its store with other code (the web: localStorage of the older views) may leave *their* long values out, never a screen's |
| `navigate` | `route`, `link` | go to another screen |
| `set_link` | `pairs` | the screen's state as link keys changed (the web: the address bar) |
| `intent` | `name`, `arg` | something only the screen's host knows (a fragment inside an older view) |

`give` with no bytes means "could not be had". What each shell does for
each effect: `docs/parity.md`.

## Work beside the UI

A screen may start work that takes time (a file decoded, a text read). The
shell gives the session a runner (threads natively; a later turn of the
event loop on the web) and a way to wake it. Nothing of this is on the
wire: a screen that works shows a `progress` node, and what the work brings
arrives as a patch the next time the shell asks (`take_changes` after
`changed()`). `working()` says whether anything still runs.

## What the tools of an app share

Screens of one running app work on the same things: the luminaire, the
sensors at hand, the units. That state is the app's (`eulumdat_app::app::
AppCtx`), not a screen's and not on the wire: every screen's environment
carries it, a screen reads it when it is refreshed and changes it from its
handlers. When one screen changes it, every open session has news and its
shell is woken like for work beside the UI, so all of them show the same
luminaire.

A shell that opens files itself (a document the system hands the app, a
start-up link) puts them into the same state (`AppCtx::open_file`), and
builds its navigation from the catalogue of tools
(`eulumdat_app::screens::catalog`): routes with their titles, groups and
one line on what each does, in the user's language.

### A screen inside an app's own views

Until the web's older views have moved, shared screens stand among them, in
three ways (`crates/eulumdat-wasm/src/shell`):

- **A tool of the app** (`shell::tool(route, class)`): the screen as it is
  by itself, on the app's state. The editor's own signals and that state are
  kept in step by one bridge (`shell::bridge`: the luminaire, its file name,
  the units, both ways), so the screen shows what the editor shows and an
  edit made in it is the editor's.
- **A page or a card with the host's own data** (`Diagrams::page(views)`,
  `Diagrams::card(view)`, `Validation::hosted()`): the host brings the
  luminaire (`show`), because it is not the app's (a row of the dashboard) or
  because the host splits one tool over several of its tabs.
- **A fragment** of a larger old view (the Light scene's panel, the
  Interior plan): the host brings the state, follows the model and answers
  the screen's intents.

A screen says in its model which it is (`hosted`, a frame), never by
looking at the platform.

## What a renderer must do

1. Draw every kind (no default branch: a new kind must not compile or must
   fail a test). An unknown kind in a newer tree is drawn as nothing.
2. Keep a control's element while its node changes; apply patches by id.
3. Follow the editing rules above.
4. Hit-test handles, keep the grip, send positions in world coordinates.
5. Fetch resources by id and revision; never keep an old revision.
6. Do the shell's part for every effect, or say so in `docs/parity.md`.
7. Pass its checks against the gallery, in its own UI test tool, and read
   the golden files with no kind unknown.
