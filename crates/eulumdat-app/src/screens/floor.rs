//! The Interior designer's whole floor (a part the designer shows in its
//! "Whole floor" mode; route `floor` by itself): a plan under the rooms
//! (DXF, PDF, SVG, a picture or scan of a plan, or a building model's
//! storey), its scale and turn, its layers, the texts of a plan picture
//! read by text recognition (names, dimensions: a picture not drawn to
//! scale is sized by its dimensions), the rooms found between its walls,
//! picked with a tap or drawn, and a table with every room's type, height,
//! luminaire and result. "✎ Design" asks the host (the designer) to open a
//! room ([`intent::DESIGN_ROOM`]); what the designer changes comes back with
//! [`FloorPart::room_designed`].
//!
//! The floor is kept in the app's project in use (item `floor-<id>`, the
//! plan's file as a document item beside it) after each change; the
//! project's floors are offered to switch to. Reading a plan, finding rooms
//! and reading texts run beside the UI.

use crate::app::CandelabraExt;
use std::collections::HashMap;
use std::sync::Arc;

use eulumdat::zonal::floor::PlanText;
use eulumdat::zonal::{FloorDesign, FloorRoom, FloorTotals, RoomParams, RoomPreset, RoomSummary};
use eulumdat::{CuTable, Eulumdat};
use eulumdat_digitize::floorplan::dims::Fit;
use eulumdat_digitize::floorplan::rooms::{self, FindSettings, RoomError, RoomFinder, RoomOutline};
use eulumdat_digitize::floorplan::{Placement, PlanDimensions};
use eulumdat_digitize::ocr;

use crate::floor_plan::{self as fp, PlanSource};
use eulumdat::emergency::{EmphasisKind, FloorGrid, PlaceCategory};

mod escape;
use crate::ocr_reader::{OcrReader, OCR_FILES};
use crate::project::{ItemKind, ProjectItem, DEMO_ID, DOCUMENT_MAX_BYTES};
use crate::ui::node::{Align, Claims, DrawOp, Space};
use crate::ui::{
    fill, key_of, Column, Cx, Effect, Env, LinkPairs, Opt, PointerPhase, Resource, Row, Screen,
    Tone, Ui,
};
pub use escape::{EmOut, OPEN_FLOOR_SCENE};

/// What the floor asks of its host.
pub mod intent {
    /// Open a room in the designer: `{"room": <id>}`.
    pub const DESIGN_ROOM: &str = "design_room";
}

/// Stored value: pictures are read by text recognition as they open.
pub const OCR_AUTO: &str = "ocr_auto";

/// Height of the plan on screen (points).
const PLAN_HEIGHT: f32 = 520.0;

/// What a tap on the plan does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    /// Selects the room under it.
    #[default]
    None,
    /// Takes the room under it from the plan.
    Pick,
    /// A corner of a room drawn by hand.
    Draw,
    /// One of two points of a known distance.
    Scale,
    /// A point of an escape route's centre line.
    Route,
    /// A point of emphasis (an exit, a fire extinguisher …).
    Point(EmphasisKind),
}

/// One room's result: its numbers and its luminaires on the floor.
#[derive(Clone, Debug)]
pub struct RoomOut {
    pub summary: RoomSummary,
    pub positions: Vec<(f64, f64)>,
}

/// A luminaire a room can light with, ready to compute.
#[derive(Clone)]
struct Lum {
    ldt: Arc<Eulumdat>,
    cu: Arc<CuTable>,
}

impl Lum {
    fn of(ldt: Arc<Eulumdat>) -> Self {
        let cu = Arc::new(CuTable::calculate(&ldt));
        Self { ldt, cu }
    }
}

/// What is made from the rest and kept by keys.
#[derive(Clone, Default)]
struct Kept {
    /// The room finder of a plan, its placement and layers.
    finder: Option<(u64, Arc<RoomFinder>)>,
    /// The dimensions written on the plan (by the plan read).
    dims: Option<(usize, Arc<PlanDimensions>)>,
    /// Each room's result by its key.
    rooms: HashMap<String, (u64, Arc<RoomOut>)>,
    /// The project's luminaires, parsed (by item id: its content's hash).
    lums: HashMap<String, Option<Lum>>,
    /// The app's luminaire (by its document).
    loaded: Option<(usize, Lum)>,
    /// The floor's emergency lighting, placed and checked.
    em: Option<(u64, Arc<EmOut>)>,
    /// The floor in emergency mode (shown on request).
    em_grid: Option<(u64, Arc<FloorGrid>)>,
}

/// A message under the floor's bar.
#[derive(Clone, Debug, PartialEq)]
struct Status {
    text: String,
    tone: Tone,
}

/// The floor's state.
#[derive(Clone)]
pub struct FloorPart {
    pub floor: FloorDesign,
    /// The project the floor was shown for: another chosen shows its floor.
    project: String,
    /// The floor as kept last (its JSON's hash).
    saved: u64,
    /// The floor was opened for the app's project.
    ready: bool,
    /// The floor to open (a floor's id), else the project's newest.
    want: Option<String>,
    /// The plan read from its file (not stored: read again from the
    /// project's document).
    pub plan: Option<Arc<PlanSource>>,
    /// The document the plan was read (or is being read) from.
    plan_of: String,
    pub tool: Tool,
    /// The corners or points the tool has so far (m).
    pub wip: Vec<(f64, f64)>,
    pub selected: Option<String>,
    /// The distance between the two scale points (m).
    pub distance: f64,
    status: Option<Status>,
    /// A plan file being read: its name and token.
    reading: Option<(String, String)>,
    building: Option<Arc<eulumdat_ifc::Building>>,
    storey: Option<usize>,
    ifc_name: String,
    ocr: OcrReader,
    /// Texts are to be read when the recognition's files are here (true:
    /// as the plan opened).
    wants_text: Option<bool>,
    /// The rooms' results, in the order of the rooms.
    pub results: Vec<(String, Arc<RoomOut>)>,
    kept: Kept,
    /// The next escape route's width (m) and place.
    pub route_width: f64,
    pub route_place: PlaceCategory,
    /// The plan shows the floor in emergency mode.
    pub em_view: bool,
}

impl Default for FloorPart {
    fn default() -> Self {
        Self {
            floor: FloorDesign::new("", ""),
            project: String::new(),
            saved: 0,
            ready: false,
            want: None,
            plan: None,
            plan_of: String::new(),
            tool: Tool::None,
            wip: Vec::new(),
            selected: None,
            distance: 0.0,
            status: None,
            reading: None,
            building: None,
            storey: None,
            ifc_name: String::new(),
            ocr: OcrReader::default(),
            wants_text: None,
            results: Vec::new(),
            kept: Kept::default(),
            route_width: 2.0,
            route_place: PlaceCategory::EscapeCorridor,
            em_view: false,
        }
    }
}

/// A floor's id: the time, made unique among `taken`.
fn new_id(taken: &[String]) -> String {
    let mut t = crate::projects::now().max(0.0) as u64;
    loop {
        let id = format!("{t:x}");
        if !taken.contains(&id) {
            return id;
        }
        t += 1;
    }
}

/// The floors kept in the project in use: (floor id, name, the floor).
fn project_floors(env: &Env) -> Vec<(String, String, String)> {
    env.app.read(|s| {
        s.projects
            .current()
            .map(|p| {
                p.floors()
                    .filter_map(|i| {
                        let f: FloorDesign = serde_json::from_str(&i.content).ok()?;
                        Some((f.id, i.name.clone(), i.content.clone()))
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}

/// A room's luminaire's name: the project item's, else "Loaded
/// luminaire".
fn luminaire_name(env: &Env, id: Option<&str>) -> String {
    id.and_then(|id| {
        env.app.read(|s| {
            s.projects
                .current()
                .and_then(|p| p.items.iter().find(|i| i.id == id))
                .map(|i| i.name.clone())
        })
    })
    .unwrap_or_else(|| env.locale.zonal_designer.floor.loaded_luminaire.clone())
}

impl FloorPart {
    /// The floor for the app's project in use: the one named `want` (a
    /// floor's id), else its newest floor, else a new one.
    pub fn opened(env: &Env, want: Option<&str>) -> Self {
        let mut part = Self::default();
        part.load(env, want);
        part
    }

    /// A floor kept while its page was away, shown again: a plan file or
    /// the recognition's files being read are not waited for, a plan not
    /// read yet is read again.
    pub fn resumed(mut self) -> Self {
        self.reading = None;
        self.wants_text = None;
        self.ocr = OcrReader::default();
        if self.plan.is_none() {
            self.plan_of.clear();
        }
        self
    }

    /// A floor opened when it is first shown: the one named `want` (a
    /// floor's id), else the project's newest.
    pub fn wanting(want: Option<String>) -> Self {
        Self {
            want,
            ..Self::default()
        }
    }

    fn load(&mut self, env: &Env, want: Option<&str>) {
        let floors = project_floors(env);
        let found = floors
            .iter()
            .find(|f| Some(f.0.as_str()) == want)
            .or_else(|| floors.first())
            .and_then(|f| serde_json::from_str::<FloorDesign>(&f.2).ok());
        self.project = env.app.read(|s| s.projects.current_id().to_string());
        match found {
            Some(f) => {
                self.saved = key_of(&serde_json::to_string(&f).unwrap_or_default());
                self.set_floor(f);
            }
            None => {
                let taken: Vec<String> = floors.iter().map(|f| f.0.clone()).collect();
                let name = fill(
                    &env.locale.zonal_designer.floor.default_name,
                    &[("{n}", (floors.len() + 1).to_string())],
                );
                self.saved = 0;
                self.set_floor(FloorDesign::new(&new_id(&taken), &name));
            }
        }
        self.ready = true;
    }

    /// Show another floor: its plan is read again, the tools put away.
    fn set_floor(&mut self, f: FloorDesign) {
        self.floor = f;
        self.plan = None;
        self.plan_of.clear();
        self.tool = Tool::None;
        self.wip.clear();
        self.selected = None;
        self.status = None;
        self.building = None;
        self.results.clear();
        self.kept = Kept {
            lums: std::mem::take(&mut self.kept.lums),
            loaded: self.kept.loaded.take(),
            ..Kept::default()
        };
    }

    /// The plan thrown away with everything found on it (rooms, doors,
    /// escape routes): the floor is as it was before a plan was opened.
    fn discard_plan(&mut self) {
        let mut f = self.floor.clone();
        f.plan = None;
        f.rooms.clear();
        f.doors.clear();
        f.emergency = None;
        self.set_floor(f);
    }

    /// The floor has nothing to keep yet (no plan, no rooms).
    fn is_empty(&self) -> bool {
        self.floor.plan.is_none() && self.floor.rooms.is_empty()
    }

    /// A room by its id.
    pub fn room(&self, id: &str) -> Option<&FloorRoom> {
        self.floor.rooms.iter().find(|r| r.id == id)
    }

    /// The designer changed a room of the floor (its link's query): its
    /// design and outline follow.
    pub fn room_designed(&mut self, id: &str, query: &str) {
        if let Some(r) = self.floor.rooms.iter_mut().find(|r| r.id == id) {
            if r.design != query {
                r.set_design(query);
            }
        }
    }

    /// A room's result, when computed.
    pub fn result(&self, id: &str) -> Option<&RoomOut> {
        self.results
            .iter()
            .find(|r| r.0 == id)
            .map(|r| r.1.as_ref())
    }

    /// The floor's totals.
    pub fn totals(&self) -> FloorTotals {
        let rooms: Vec<RoomSummary> = self.results.iter().map(|r| r.1.summary.clone()).collect();
        FloorTotals::of(&rooms)
    }

    fn say(&mut self, text: impl Into<String>, tone: Tone) {
        self.status = Some(Status {
            text: text.into(),
            tone,
        });
    }

    /// The dimensions written on the plan (its own texts, or those read).
    fn dims(&self) -> Option<Arc<PlanDimensions>> {
        self.kept.dims.as_ref().map(|d| d.1.clone())
    }

    /// The plan's placement as it stands.
    fn placement(&self) -> Option<Placement> {
        self.floor.plan.as_ref().map(fp::placement_of)
    }

    /// The layers hidden as they stand.
    fn hidden(&self) -> Option<Vec<bool>> {
        let (src, r) = (self.plan.as_ref()?, self.floor.plan.as_ref()?);
        Some(fp::hidden_of(&src.drawing, r))
    }

    // ---- what changes the floor

    /// A new placement: the rooms already found move with the drawing.
    fn replace_placement(&mut self, new: Placement, from: Option<String>) {
        let Some(old) = self.placement() else {
            return;
        };
        for r in &mut self.floor.rooms {
            let outline: Vec<(f64, f64)> = r
                .outline
                .iter()
                .map(|p| new.apply(old.invert(*p)))
                .collect();
            let p = r.params();
            r.set_outline(outline, p);
            for f in &mut r.fixtures {
                for q in &mut f.outline {
                    *q = new.apply(old.invert(*q));
                }
            }
        }
        if let Some(r) = self.floor.plan.as_mut() {
            r.metres_per_unit = new.metres_per_unit;
            r.rotation_deg = new.rotation_deg;
            r.offset = new.offset;
            r.stretch = new.stretch.as_ref().map(fp::plan_stretch);
            if let Some(f) = from {
                r.scale_from = f;
            }
        }
        self.kept.finder = None;
    }

    /// The scale (or stretch) the plan's dimensions give, applied: how many
    /// were used.
    fn use_dimensions(&mut self) -> Option<usize> {
        let (old, src, dims) = (self.placement()?, self.plan.clone()?, self.dims()?);
        let sc = dims.scale.as_ref()?;
        let hid = self.hidden().unwrap_or_default();
        let n = sc.used.len();
        let (new, from) = match &sc.fit {
            Fit::Uniform(m) => (
                Placement::fit(&src.drawing, &hid, *m, old.rotation_deg),
                format!("dims:{n}"),
            ),
            Fit::Stretched(st) => (
                Placement::fit_with(&src.drawing, &hid, 1.0, old.rotation_deg, Some(st.clone())),
                format!("dims-stretch:{n}"),
            ),
        };
        self.replace_placement(new, Some(from));
        Some(n)
    }

    /// The two scale points are `metres` apart.
    fn apply_scale(&mut self, metres: f64) {
        if self.wip.len() != 2 || metres <= 0.0 {
            return;
        }
        let (Some(old), Some(src)) = (self.placement(), self.plan.clone()) else {
            return;
        };
        // the two points in drawing units (a stretch gives way to one scale)
        let (a, b) = (old.invert(self.wip[0]), old.invert(self.wip[1]));
        let units = (b.0 - a.0).hypot(b.1 - a.1);
        if units <= 0.0 {
            return;
        }
        let hid = self.hidden().unwrap_or_default();
        let new = Placement::fit(&src.drawing, &hid, metres / units, old.rotation_deg);
        self.replace_placement(new, Some("points".into()));
        self.wip.clear();
        self.tool = Tool::None;
        self.status = None;
    }

    /// Turn the plan so that its walls run along the axes.
    fn align(&mut self, env: &Env) {
        let (Some(old), Some(src)) = (self.placement(), self.plan.clone()) else {
            return;
        };
        let hid = self.hidden().unwrap_or_default();
        let Some(a) = src.drawing.dominant_angle(&hid) else {
            return;
        };
        let new = Placement::fit_with(&src.drawing, &hid, old.metres_per_unit, -a, old.stretch);
        self.replace_placement(new, None);
        let text = fill(
            &env.locale.zonal_designer.floor.aligned,
            &[("{deg}", format!("{:.2}", -a))],
        );
        self.say(text, Tone::Good);
    }

    /// Rooms found on the plan join the floor: how many.
    fn add_found(&mut self, found: Vec<RoomOutline>, env: &Env) -> usize {
        fp::add_found(
            &mut self.floor,
            found,
            &env.locale.zonal_designer.floor.unnamed,
        )
    }

    /// Find the rooms of the plan: all (`at` = `None`) or the one at a
    /// point. The walls are traced beside the UI the first time.
    fn find(&mut self, at: Option<(f64, f64)>, cx: &mut Cx<'_, Self>) {
        let t = &cx.env.locale.zonal_designer.floor;
        let (Some(src), Some(r)) = (self.plan.clone(), self.floor.plan.clone()) else {
            self.say(t.no_rooms.clone(), Tone::Error);
            return;
        };
        let hidden = fp::hidden_of(&src.drawing, &r);
        let ignore = self.dims().map(|d| d.ignore.clone()).unwrap_or_default();
        let key = key_of(&(
            Arc::as_ptr(&src) as usize,
            r.metres_per_unit.to_bits(),
            r.rotation_deg.to_bits(),
            r.offset.0.to_bits(),
            r.offset.1.to_bits(),
            &hidden,
            r.close_gaps.to_bits(),
            format!("{:?}", r.stretch),
        ));
        let cached = self
            .kept
            .finder
            .as_ref()
            .filter(|f| f.0 == key)
            .map(|f| f.1.clone());
        let unknown = r.scale_from == "unknown";
        cx.spawn(
            "floor_rooms",
            move |job| -> Result<Searched, String> {
                let mut scaled = None;
                let finder = match cached {
                    Some(f) => f,
                    None => {
                        job.progress(0.1, "walls");
                        // layers the user hid stay out; others hidden at
                        // first may still close a stamped room
                        let user_hidden: Vec<bool> = src
                            .drawing
                            .layers
                            .iter()
                            .map(|l| r.hidden_layers.contains(&l.name))
                            .collect();
                        let mut s =
                            FindSettings::for_drawing(&src.drawing, hidden.clone(), &user_hidden);
                        s.close_gaps = r.close_gaps;
                        // dimension lines are no walls
                        s.ignore = ignore;
                        let pl = fp::placement_of(&r);
                        let f = RoomFinder::new(&src.drawing, &pl, &s)?;
                        // a scale not known: the room stamps' stated areas
                        // may give it
                        match f.stamp_scale().filter(|_| unknown) {
                            Some((k, n)) => {
                                job.progress(0.35, "walls");
                                let new = Placement::fit_with(
                                    &src.drawing,
                                    &hidden,
                                    pl.metres_per_unit * k,
                                    pl.rotation_deg,
                                    None,
                                );
                                let f = RoomFinder::new(&src.drawing, &new, &s)?;
                                scaled = Some((new, n));
                                Arc::new(f)
                            }
                            None => Arc::new(f),
                        }
                    }
                };
                job.progress(0.6, "rooms");
                let found = match at {
                    None => Found::All(finder.all_rooms()),
                    Some(p) => {
                        // a point picked before the stamps gave the scale
                        let p = match &scaled {
                            Some((new, _)) => new.apply(fp::placement_of(&r).invert(p)),
                            None => p,
                        };
                        Found::At(Box::new(finder.room_at(p)))
                    }
                };
                Ok((key, finder, found, scaled))
            },
            |m, result, cx| {
                let t = &cx.env.locale.zonal_designer.floor;
                match result {
                    Err(why) => m.say(fill(&t.failed, &[("{error}", why)]), Tone::Error),
                    Ok((key, finder, found, scaled)) => {
                        match scaled {
                            // the stamps gave the scale: the plan takes it (the
                            // finder was made for it)
                            Some((pl, n)) => {
                                m.replace_placement(pl, Some(format!("stamps:{n}")));
                            }
                            None => m.kept.finder = Some((key, finder)),
                        }
                        match found {
                            Found::All(all) => {
                                let n = m.add_found(all, cx.env);
                                if n == 0 {
                                    m.say(t.none_found.clone(), Tone::Error);
                                } else {
                                    m.say(fill(&t.found, &[("{n}", n.to_string())]), Tone::Good);
                                }
                            }
                            Found::At(at) => match *at {
                                Ok(r) if r.hatched => m.say(t.room_hatched.clone(), Tone::Error),
                                Ok(r) => {
                                    if m.add_found(vec![r], cx.env) > 0 {
                                        m.say(fill(&t.found, &[("{n}", "1".into())]), Tone::Good);
                                    }
                                }
                                Err(e) => {
                                    let text = match e {
                                        RoomError::Open => t.room_open.clone(),
                                        RoomError::TooSmall => t.room_small.clone(),
                                        RoomError::OnWall => t.on_wall.clone(),
                                        RoomError::Outside => t.outside.clone(),
                                    };
                                    m.say(text, Tone::Error);
                                }
                            },
                        }
                    }
                }
            },
        );
    }

    /// Read a plan file's bytes (beside the UI).
    fn read_file(&mut self, name: String, bytes: Vec<u8>, cx: &mut Cx<'_, Self>) {
        let t = &cx.env.locale.zonal_designer.floor;
        self.say(fill(&t.reading, &[("{name}", name.clone())]), Tone::Normal);
        if fp::kind_of(&name) == "ifc" {
            cx.spawn(
                "floor_plan",
                move |job| {
                    job.progress(0.2, "model");
                    let text = String::from_utf8_lossy(&bytes);
                    eulumdat_ifc::Building::parse(&text).map(|b| (name, b))
                },
                |m, result, cx| match result {
                    Ok((name, b)) => {
                        m.storey =
                            (0..b.storeys.len()).find(|&s| !b.storey_plans(Some(s)).is_empty());
                        m.ifc_name = name;
                        m.building = Some(Arc::new(b));
                        m.status = None;
                    }
                    Err(why) => {
                        let t = &cx.env.locale.zonal_designer.floor;
                        m.say(fill(&t.failed, &[("{error}", why)]), Tone::Error);
                    }
                },
            );
            return;
        }
        cx.spawn(
            "floor_plan",
            move |job| {
                job.progress(0.2, "plan");
                fp::read_plan(&name, &bytes, None).map(|src| (src, bytes))
            },
            |m, result, cx| match result {
                Ok((src, bytes)) => m.take_plan(src, bytes, cx),
                Err(why) => {
                    let t = &cx.env.locale.zonal_designer.floor;
                    m.say(fill(&t.failed, &[("{error}", why)]), Tone::Error);
                }
            },
        );
    }

    /// A plan read from a file the user opened: kept in the project, placed.
    fn take_plan(&mut self, src: PlanSource, bytes: Vec<u8>, cx: &mut Cx<'_, Self>) {
        let env = cx.env;
        let document = if bytes.len() <= DOCUMENT_MAX_BYTES {
            let item = ProjectItem::document(&src.name, &bytes, crate::projects::now());
            env.app.update(|s| s.projects.put(item))
        } else {
            String::new()
        };
        self.project = env.app.read(|s| s.projects.current_id().to_string());
        let kind = fp::kind_of(&src.name);
        let mut r = fp::first_placement(&src.drawing, kind, document.clone());
        r.page = src.page;
        let notes = src.drawing.notes.join("; ");
        let picture = src.drawing.ink.is_some();
        let unknown = r.scale_from == "unknown";
        self.floor.plan = Some(r);
        self.plan = Some(Arc::new(src));
        self.plan_of = document;
        self.kept.finder = None;
        self.kept.dims = None;
        self.status = (!notes.is_empty()).then_some(Status {
            text: notes,
            tone: Tone::Normal,
        });
        // a picture: its texts (names, dimensions) read now when the text
        // recognition is switched on, else a hint
        if picture {
            if env.stored(OCR_AUTO) == Some("1") {
                self.read_texts(true, cx);
            } else if unknown {
                let hint = env.locale.zonal_designer.floor.rd_hint.clone();
                self.say(hint, Tone::Normal);
            }
        }
    }

    /// Read the texts of a plan picture (room names, dimensions); `auto`:
    /// as it opened (the dimensions then size the plan only when its scale
    /// is not known).
    fn read_texts(&mut self, auto: bool, cx: &mut Cx<'_, Self>) {
        let Some(src) = self.plan.clone() else {
            return;
        };
        if src.drawing.ink.is_none() {
            return;
        }
        let Some(source) = self.ocr.source(cx) else {
            self.wants_text = Some(auto);
            let text = cx.env.locale.zonal_designer.floor.rd_loading.clone();
            self.say(text, Tone::Normal);
            return;
        };
        self.wants_text = None;
        let text = cx.env.locale.zonal_designer.floor.rd_reading.clone();
        self.say(text, Tone::Normal);
        cx.spawn(
            "floor_text",
            move |job| -> Result<(Arc<ocr::Ocr>, Vec<PlanText>, f64), String> {
                if source.needs_making() {
                    job.progress(0.02, "load");
                }
                let reader = source.make()?;
                let ink = src.drawing.ink.as_ref().ok_or("no picture")?;
                let rgb: Vec<u8> = ink.grey.iter().flat_map(|&g| [g, g, g]).collect();
                job.progress(0.1, "read");
                let lines = reader.read_large(
                    ocr::Picture {
                        data: &rgb,
                        width: ink.width,
                        height: ink.height,
                        channels: 3,
                    },
                    |done, of| {
                        job.progress(0.1 + 0.9 * done as f32 / of.max(1) as f32, "read");
                        !job.cancelled()
                    },
                )?;
                // pixels → drawing units (a scanned page's picture has a frame)
                let (fx0, fy0, fx1, fy1) = ink.frame;
                let (ux, uy) = (
                    (fx1 - fx0) / ink.width as f64,
                    (fy1 - fy0) / ink.height as f64,
                );
                let texts = lines
                    .iter()
                    .map(|l| PlanText {
                        text: l.text.clone(),
                        x0: fx0 + f64::from(l.x0) * ux,
                        y0: fy0 + f64::from(l.y0) * uy,
                        x1: fx0 + f64::from(l.x1) * ux,
                        y1: fy0 + f64::from(l.y1) * uy,
                        turn: l.turn,
                    })
                    .collect();
                Ok((reader, texts, job.seconds()))
            },
            move |m, result, cx| {
                let t = &cx.env.locale.zonal_designer.floor;
                match result {
                    Err(why) => m.say(fill(&t.failed, &[("{error}", why)]), Tone::Error),
                    Ok((reader, texts, secs)) => {
                        m.ocr.keep(reader);
                        m.texts_read(texts, secs, auto, cx.env);
                    }
                }
            },
        );
    }

    /// The texts read go into the plan (and its floor): the dimensions
    /// among them size the plan.
    fn texts_read(&mut self, texts: Vec<PlanText>, secs: f64, auto: bool, env: &Env) {
        let t = &env.locale.zonal_designer.floor;
        let Some(src) = self.plan.clone() else {
            return;
        };
        let mut drawing = src.drawing.clone();
        drawing.texts.retain(|l| !l.read);
        fp::with_texts(&mut drawing, &texts);
        let n = texts.len();
        let known = self
            .floor
            .plan
            .as_ref()
            .is_some_and(|r| r.scale_from != "unknown");
        if let Some(r) = self.floor.plan.as_mut() {
            r.texts = texts;
        }
        let dims = Arc::new(drawing.dimensions());
        // a scanned PDF page knows its paper: a scale note read on it
        // ("M 1:100") gives the scale before any dimension does
        let note = drawing
            .paper_mm
            .zip(drawing.scale_note())
            .filter(|_| !known);
        self.plan = Some(Arc::new(PlanSource {
            name: src.name.clone(),
            drawing,
            picture: src.picture.clone(),
            page: src.page,
            pages: src.pages,
        }));
        let at = self.plan.as_ref().map_or(0, |p| Arc::as_ptr(p) as usize);
        self.kept.dims = Some((at, dims.clone()));
        self.kept.finder = None;
        let mut text = fill(
            &t.rd_done,
            &[("{n}", n.to_string()), ("{s}", format!("{secs:.1}"))],
        );
        if let Some((mm, n)) = note {
            if let (Some(old), Some(src)) = (self.placement(), self.plan.clone()) {
                let hid = self.hidden().unwrap_or_default();
                let new =
                    Placement::fit(&src.drawing, &hid, mm * n as f64 / 1000.0, old.rotation_deg);
                self.replace_placement(new, Some(format!("note:{n}")));
                text.push_str(" · ");
                text.push_str(&fill(&t.scale_note, &[("{n}", n.to_string())]));
            }
        } else if dims.scale.is_some() {
            if !(auto && known) {
                if let Some(k) = self.use_dimensions() {
                    text.push_str(" · ");
                    text.push_str(&fill(
                        &t.rd_dims,
                        &[("{n}", k.to_string()), ("{list}", fp::dims_list(&dims))],
                    ));
                }
            }
        } else {
            text.push_str(" · ");
            text.push_str(&t.rd_no_dims);
        }
        self.say(text, Tone::Good);
    }

    /// A building model's storey becomes the floor: its rooms, their
    /// luminaires (into the project), doors and exits.
    fn take_storey(&mut self, env: &Env) {
        let Some(b) = self.building.clone() else {
            return;
        };
        let floors = project_floors(env);
        let taken: Vec<String> = floors.iter().map(|f| f.0.clone()).collect();
        let standard = crate::emergency_plan::standard_for_language(
            &env.lang,
            env.stored("region").unwrap_or(&env.lang),
        );
        let (mut floor, photometries) =
            fp::storey_floor(&b, self.storey, &self.ifc_name, &new_id(&taken), standard);
        let base = self
            .ifc_name
            .trim_end_matches(".ifc")
            .trim_end_matches(".IFC")
            .to_string();
        let mut items: HashMap<String, String> = HashMap::new();
        for (ph, name, ldt) in photometries {
            let item = crate::projects::item_of(
                &format!("{base} · {name}.ldt"),
                ldt.as_bytes(),
                ItemKind::Luminaire,
            );
            let id = env.app.update(|s| s.projects.put(item));
            items.insert(format!("ifc:{ph}"), id);
        }
        for r in &mut floor.rooms {
            r.luminaire = r.luminaire.as_ref().and_then(|k| items.get(k).cloned());
        }
        let n = floor.rooms.len();
        self.saved = 0;
        self.set_floor(floor);
        self.project = env.app.read(|s| s.projects.current_id().to_string());
        let t = &env.locale.zonal_designer.floor;
        self.say(fill(&t.found, &[("{n}", n.to_string())]), Tone::Good);
    }

    /// A tap on the plan (m), at `px` pixels per metre.
    fn tap(&mut self, p: (f64, f64), px: f64, cx: &mut Cx<'_, Self>) {
        let px = px.max(1e-6);
        match self.tool {
            Tool::Pick => self.find(Some(p), cx),
            Tool::Draw => {
                let q = self.snap(p, 10.0 / px);
                let close = self.wip.len() >= 3
                    && (self.wip[0].0 - q.0).hypot(self.wip[0].1 - q.1) <= 12.0 / px;
                if close {
                    self.close_room(cx.env);
                } else {
                    self.wip.push(q);
                }
            }
            Tool::Scale => {
                let q = self.snap(p, 10.0 / px);
                if self.wip.len() >= 2 {
                    self.wip.clear();
                }
                self.wip.push(q);
            }
            Tool::Route | Tool::Point(_) => self.escape_tap(p, px, cx),
            Tool::None => {
                self.selected = self
                    .floor
                    .rooms
                    .iter()
                    .rev()
                    .find(|r| rooms::inside(&r.outline, p))
                    .map(|r| r.id.clone());
            }
        }
    }

    /// The corners drawn so far become a room.
    fn close_room(&mut self, env: &Env) {
        if self.wip.len() < 3 {
            return;
        }
        let pts = std::mem::take(&mut self.wip);
        self.tool = Tool::None;
        let id = self.floor.next_room_id();
        let n = self.floor.rooms.len() + 1;
        let name = fill(
            &env.locale.zonal_designer.floor.unnamed,
            &[("{n}", n.to_string())],
        );
        let h = self.floor.height;
        self.floor.rooms.push(FloorRoom::new(&id, &name, pts, h));
        self.selected = Some(id);
        self.status = None;
    }

    /// The drawn walls' ends and the rooms' corners within `max` of `p`:
    /// the nearest, else `p`.
    fn snap(&self, p: (f64, f64), max: f64) -> (f64, f64) {
        let mut best = (max, p);
        let mut try_point = |q: (f64, f64)| {
            let d = (q.0 - p.0).hypot(q.1 - p.1);
            if d <= best.0 {
                best = (d, q);
            }
        };
        if let (Some(src), Some(pl), Some(hid)) = (&self.plan, self.placement(), self.hidden()) {
            for s in src
                .drawing
                .segments
                .iter()
                .filter(|s| !hid.get(s.layer).copied().unwrap_or(false))
                .take(60_000)
            {
                try_point(pl.apply(s.a));
                try_point(pl.apply(s.b));
            }
        }
        for r in &self.floor.rooms {
            r.outline.iter().for_each(|q| try_point(*q));
        }
        best.1
    }

    // ---- derived

    /// The luminaire of a room (`None`: the app's luminaire).
    fn lum(&mut self, env: &Env, id: Option<&str>) -> Option<Lum> {
        let id = match id {
            Some(id) => id,
            None => return self.kept.loaded.as_ref().map(|l| l.1.clone()),
        };
        if let Some(hit) = self.kept.lums.get(id) {
            return hit.clone().or_else(|| self.lum(env, None));
        }
        let parsed = env
            .app
            .read(|s| {
                s.projects
                    .current()
                    .and_then(|p| p.items.iter().find(|i| i.id == id).cloned())
            })
            .and_then(|item| crate::projects::luminaire_of(&item).ok())
            .map(|l| Lum::of(l.ldt));
        self.kept.lums.insert(id.to_string(), parsed.clone());
        parsed.or_else(|| self.lum(env, None))
    }

    /// Every room computed (a room again only when its design, outline or
    /// luminaire changed).
    fn compute(&mut self, env: &Env) {
        let loaded = env.app.luminaire().map(|l| l.ldt);
        let at = loaded.as_ref().map_or(0, |l| Arc::as_ptr(l) as usize);
        if self.kept.loaded.as_ref().map(|l| l.0) != Some(at) {
            self.kept.loaded = loaded.map(|l| (at, Lum::of(l)));
        }
        let rooms = self.floor.rooms.clone();
        let mut results = Vec::with_capacity(rooms.len());
        for r in &rooms {
            let Some(lum) = self.lum(env, r.luminaire.as_deref()) else {
                continue;
            };
            let origin = r.origin();
            let key = key_of(&(
                &r.design,
                origin.0.to_bits(),
                origin.1.to_bits(),
                Arc::as_ptr(&lum.ldt) as usize,
            ));
            let out = match self.kept.rooms.get(&r.id).filter(|k| k.0 == key) {
                Some(hit) => hit.1.clone(),
                None => {
                    let p = r.params();
                    let zr = p.compute(&lum.ldt, &lum.cu, true);
                    let positions = zr
                        .layout
                        .positions()
                        .iter()
                        .map(|&(x, y)| (x + origin.0, y + origin.1))
                        .collect();
                    let out = Arc::new(RoomOut {
                        summary: RoomSummary::of(&p, &zr),
                        positions,
                    });
                    self.kept.rooms.insert(r.id.clone(), (key, out.clone()));
                    out
                }
            };
            results.push((r.id.clone(), out));
        }
        self.kept
            .rooms
            .retain(|id, _| rooms.iter().any(|r| &r.id == id));
        self.results = results;
    }

    /// Another project chosen: its floor is shown (the floor shown stays
    /// when it is kept there, or when it leaves the Demo with what was
    /// done there).
    fn follow_project(&mut self, env: &Env) {
        let current = env.app.read(|s| s.projects.current_id().to_string());
        if current == self.project {
            return;
        }
        let kept_there = project_floors(env).iter().any(|f| f.0 == self.floor.id);
        let carried = self.project == DEMO_ID && !self.is_empty();
        if kept_there || carried {
            self.project = current;
        } else {
            self.load(env, None);
        }
    }

    /// The plan of the floor, read again from the project's document.
    fn follow_plan(&mut self, cx: &mut Cx<'_, Self>) {
        let Some(r) = self.floor.plan.clone() else {
            self.plan = None;
            self.plan_of.clear();
            return;
        };
        if r.kind == "ifc" || r.document.is_empty() || self.plan_of == r.document {
            return;
        }
        self.plan_of = r.document.clone();
        let item = cx.env.app.read(|s| {
            s.projects
                .current()
                .and_then(|p| p.items.iter().find(|i| i.id == r.document).cloned())
        });
        let Some((name, bytes)) = item.and_then(|i| Some((i.name.clone(), i.document_bytes()?)))
        else {
            return;
        };
        cx.spawn(
            "floor_plan",
            move |job| {
                job.progress(0.2, "plan");
                let mut src = fp::read_plan(&name, &bytes, Some(r.page))?;
                fp::with_texts(&mut src.drawing, &r.texts);
                Ok::<_, String>((r.document, src))
            },
            |m, result, cx| match result {
                // (another floor or file in the meantime: not this one)
                Ok((doc, src)) if m.plan_of == doc => {
                    m.plan = Some(Arc::new(src));
                    m.kept.finder = None;
                    m.kept.dims = None;
                }
                Ok(_) => {}
                Err(why) => {
                    let t = &cx.env.locale.zonal_designer.floor;
                    m.say(fill(&t.failed, &[("{error}", why)]), Tone::Error);
                }
            },
        );
    }

    /// Keep the floor in the project when it changed.
    fn save(&mut self, cx: &mut Cx<'_, Self>) {
        // (an empty floor is not kept, unless it was kept before: a plan
        // that was thrown away must not come back with the next start)
        if cx.live() || (self.is_empty() && self.saved == 0) {
            return;
        }
        let json = serde_json::to_string(&self.floor).unwrap_or_default();
        let hash = key_of(&json);
        if hash == self.saved {
            return;
        }
        self.saved = hash;
        let item = ProjectItem::new(
            &self.floor.name,
            json,
            ItemKind::Floor,
            crate::library::LibrarySource::LocalFile,
            crate::projects::now(),
        );
        cx.env.app.update(|s| s.projects.put(item));
        self.project = cx.env.app.read(|s| s.projects.current_id().to_string());
    }

    // ---- what is shown

    /// The plan's world: the drawing's and the rooms' extents with a margin.
    fn world(&self) -> [f64; 4] {
        let b = fp::bounds(
            self.plan.as_deref(),
            self.floor.plan.as_ref(),
            &self.floor.rooms,
        );
        match b {
            Some((x0, y0, x1, y1)) => {
                let m = ((x1 - x0).max(y1 - y0) * 0.04).max(0.5);
                [x0 - m, y0 - m, x1 - x0 + 2.0 * m, y1 - y0 + 2.0 * m]
            }
            None => [0.0, 0.0, 40.0, 25.0],
        }
    }

    /// The scale as the plan has it, in words.
    fn scale_text(&self, env: &Env) -> String {
        let t = &env.locale.zonal_designer.floor;
        let Some(r) = self.floor.plan.as_ref() else {
            return String::new();
        };
        let list = || self.dims().map(|d| fp::dims_list(&d)).unwrap_or_default();
        let from = r.scale_from.as_str();
        if let Some(u) = from.strip_prefix("units:") {
            fill(&t.scale_units, &[("{unit}", u.into())])
        } else if let Some(n) = from.strip_prefix("note:") {
            fill(&t.scale_note, &[("{n}", n.into())])
        } else if let Some(u) = from.strip_prefix("assumed:") {
            fill(&t.scale_assumed, &[("{unit}", u.into())])
        } else if from == "points" {
            t.scale_set.clone()
        } else if let Some(n) = from.strip_prefix("dims-stretch:") {
            let (x, y) = r
                .stretch
                .as_ref()
                .map(|s| (s.x_scale, s.y_scale))
                .unwrap_or((r.metres_per_unit, r.metres_per_unit));
            fill(
                &t.scale_stretch,
                &[
                    ("{n}", n.into()),
                    ("{list}", list()),
                    ("{x}", format!("{:.2}", x * 100.0)),
                    ("{y}", format!("{:.2}", y * 100.0)),
                ],
            )
        } else if let Some(n) = from.strip_prefix("dims:") {
            fill(&t.scale_dims, &[("{n}", n.into()), ("{list}", list())])
        } else if let Some(n) = from.strip_prefix("stamps:") {
            fill(&t.scale_stamps, &[("{n}", n.into())])
        } else {
            t.scale_unknown.clone()
        }
    }

    /// What is drawn over the plan: the rooms (coloured by their result),
    /// what stands in them, their luminaires and names, the tool's points.
    fn overlay(&self) -> Vec<DrawOp> {
        let mut ops = Vec::new();
        for r in &self.floor.rooms {
            let out = self.result(&r.id);
            let chosen = self.selected.as_deref() == Some(r.id.as_str());
            // (in emergency mode the map under the rooms shows, not their
            // results)
            let fill = if self.em_view {
                ""
            } else {
                fp::status_fill(out.map(|o| &o.summary))
            };
            ops.push(DrawOp::Path {
                points: r.outline.iter().map(|p| [p.0, p.1]).collect(),
                closed: true,
                stroke: if chosen { "#1f6feb" } else { "#3d4450" }.into(),
                fill: fill.into(),
                width: if chosen { 2.5 } else { 1.0 },
                width_in: Space::Px,
                dash: Vec::new(),
            });
            // what stands in it, as recognised on the plan
            for fx in &r.fixtures {
                ops.push(DrawOp::Path {
                    points: fx.outline.iter().map(|p| [p.0, p.1]).collect(),
                    closed: true,
                    stroke: "#2f6f9f".into(),
                    fill: "#2f6f9f1a".into(),
                    width: 1.0,
                    width_in: Space::Px,
                    dash: vec![3.0, 2.0],
                });
                let c = rooms::centroid(&fx.outline);
                ops.push(DrawOp::Text {
                    at: [c.0, c.1],
                    text: fp::fixture_icon(&fx.kind).to_string(),
                    size: 11.0,
                    align: Align::Center,
                    color: String::new(),
                });
            }
            let normal = out
                .filter(|_| !self.em_view)
                .map(|o| o.positions.as_slice())
                .unwrap_or(&[]);
            for &(x, y) in normal {
                ops.push(DrawOp::Circle {
                    at: [x, y],
                    r: 3.0,
                    r_in: Space::Px,
                    stroke: "#6b4e00".into(),
                    fill: "#f2b632".into(),
                });
            }
            let c = rooms::centroid(&r.outline);
            ops.push(DrawOp::Text {
                at: [c.0, c.1],
                text: r.name.clone(),
                size: 12.0,
                align: Align::Center,
                color: "#1d2430".into(),
            });
        }
        self.escape_overlay(&mut ops);
        // the tool's points so far
        if !self.wip.is_empty() {
            ops.push(DrawOp::Path {
                points: self.wip.iter().map(|p| [p.0, p.1]).collect(),
                closed: false,
                stroke: "#d1242f".into(),
                fill: String::new(),
                width: 2.0,
                width_in: Space::Px,
                dash: Vec::new(),
            });
            for (i, p) in self.wip.iter().enumerate() {
                ops.push(DrawOp::Circle {
                    at: [p.0, p.1],
                    // the first corner closes a room: a larger target
                    r: if i == 0 && self.tool == Tool::Draw {
                        6.0
                    } else {
                        4.0
                    },
                    r_in: Space::Px,
                    stroke: "#991b1b".into(),
                    fill: "#d1242f".into(),
                });
            }
        }
        ops
    }
}

/// What the room finder found.
enum Found {
    All(Vec<RoomOutline>),
    At(Box<Result<RoomOutline, RoomError>>),
}

/// A room search's result: the finder's key, the finder, what it found and,
/// when the room stamps gave the plan's unknown scale, the new placement
/// with the number of stamps that agreed.
type Searched = (u64, Arc<RoomFinder>, Found, Option<(Placement, usize)>);

impl Screen for FloorPart {
    const ROUTE: &'static str = "floor";

    fn open(env: &Env, link: &LinkPairs) -> Self {
        let want = link
            .iter()
            .find(|(k, _)| k == "floor")
            .map(|(_, v)| v.as_str())
            .filter(|v| *v != "1");
        Self::opened(env, want)
    }

    fn link(&self) -> LinkPairs {
        vec![("floor".into(), "1".into())]
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        if !self.ready {
            let want = self.want.take();
            self.load(cx.env, want.as_deref());
        }
        self.follow_project(cx.env);
        self.follow_plan(cx);
        // the dimensions written on the plan, once per plan
        if let Some(src) = &self.plan {
            let at = Arc::as_ptr(src) as usize;
            if self.kept.dims.as_ref().map(|d| d.0) != Some(at) {
                self.kept.dims = Some((at, Arc::new(src.drawing.dimensions())));
            }
        } else {
            self.kept.dims = None;
        }
        if self
            .selected
            .as_ref()
            .is_some_and(|id| self.room(id).is_none())
        {
            self.selected = None;
        }
        self.compute(cx.env);
        self.compute_escape(cx.env);
        self.compute_escape_grid();
        self.save(cx);
    }

    fn bytes(&mut self, name: &str, bytes: Vec<u8>, cx: &mut Cx<'_, Self>) {
        // a file of the text recognition
        if OCR_FILES.contains(&name) {
            match self.ocr.take(name, bytes) {
                Some(Err(why)) if self.wants_text.is_some() => {
                    self.wants_text = None;
                    let t = &cx.env.locale.zonal_designer.floor;
                    self.say(fill(&t.failed, &[("{error}", why)]), Tone::Error);
                }
                Some(Ok(true)) => {
                    if let Some(auto) = self.wants_text {
                        self.read_texts(auto, cx);
                    }
                }
                _ => {}
            }
            return;
        }
        // the plan file picked last, and nothing else
        let Some((file, token)) = self.reading.clone() else {
            return;
        };
        if name != format!("file:{token}") {
            return;
        }
        self.reading = None;
        if bytes.is_empty() {
            let t = &cx.env.locale;
            let text = fill(
                &t.zonal_designer.floor.failed,
                &[("{error}", t.ui.messages.no_file.clone())],
            );
            self.say(text, Tone::Error);
            return;
        }
        self.read_file(file, bytes, cx);
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.zonal_designer.floor;
        ui.hint(&t.intro).id("intro");
        self.bar(ui);
        if let Some(b) = &self.building {
            self.storeys(ui, b);
        }
        if let Some(s) = &self.status {
            ui.notice("status", &s.text)
                .tone(s.tone)
                .hook("floor-status");
        }
        for (slot, phase) in [
            ("floor_plan", &t.reading),
            ("floor_rooms", &t.find_rooms),
            ("floor_text", &t.rd_reading),
        ] {
            if let Some(job) = ui.job(slot) {
                let text = fill(phase, &[("{name}", String::new())]);
                ui.progress(&format!("{slot}_job"), text)
                    .fraction(job.fraction.unwrap_or(0.0))
                    .on_cancel(move |_, cx| cx.cancel(slot));
            }
        }
        if self
            .floor
            .plan
            .as_ref()
            .is_some_and(|r| r.kind != "ifc" && self.plan.is_some())
        {
            self.plan_tools(ui);
        }
        self.room_tools(ui);
        self.plan_view(ui);
        ui.hint(&t.zoom_hint).id("zoom_hint");
        self.table(ui);
        if let Some(id) = &self.selected {
            if let Some(r) = self.room(id) {
                self.room_detail(ui, r);
            }
        }
        self.escape_section(ui);
        self.model_section(ui);
    }
}

impl FloorPart {
    /// The floor: chosen, named, new; a plan file opened.
    fn bar(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.zonal_designer.floor;
        let mut floors: Vec<(String, String)> = project_floors(env)
            .into_iter()
            .map(|f| (f.0, f.1))
            .collect();
        if !floors.iter().any(|f| f.0 == self.floor.id) {
            floors.insert(0, (self.floor.id.clone(), self.floor.name.clone()));
        }
        let count = floors.len();
        ui.row(|ui| {
            ui.choice(
                "floor",
                &t.floor_label,
                &self.floor.id,
                floors
                    .iter()
                    .map(|(id, name)| Opt::new(id.clone(), name.clone()))
                    .collect(),
            )
            .hook("floor-select")
            .on_change(|m, id, cx| {
                if id == m.floor.id {
                    return;
                }
                if let Some(f) = project_floors(cx.env)
                    .into_iter()
                    .find(|f| f.0 == id)
                    .and_then(|f| serde_json::from_str::<FloorDesign>(&f.2).ok())
                {
                    m.saved = key_of(&serde_json::to_string(&f).unwrap_or_default());
                    m.set_floor(f);
                }
            });
            ui.text("name", "", &self.floor.name)
                .hook("floor-name")
                .on_change(|m, v, _| {
                    let v = v.trim();
                    if !v.is_empty() {
                        m.floor.name = v.to_string();
                    }
                });
            ui.button("new", &t.new_floor)
                .hook("floor-new")
                .on_press(move |m, cx| {
                    let taken: Vec<String> =
                        project_floors(cx.env).into_iter().map(|f| f.0).collect();
                    let name = fill(
                        &cx.env.locale.zonal_designer.floor.default_name,
                        &[("{n}", (count + 1).to_string())],
                    );
                    m.saved = 0;
                    m.set_floor(FloorDesign::new(&new_id(&taken), &name));
                });
            ui.file_pick("open", &t.open_plan)
                .accept(&fp::PLAN_FILES)
                .hook("floor-open")
                .on_file(|m, file, cx| {
                    m.reading = Some((file.name.to_string(), file.token.to_string()));
                    cx.effect(Effect::ReadFile {
                        token: file.token.to_string(),
                    });
                });
        })
        .wrap()
        .id("bar");
        if let Some(src) = &self.plan {
            let d = &src.drawing;
            let info = if d.ink.is_some() {
                t.picture_info.clone()
            } else {
                fill(
                    &t.plan_info,
                    &[
                        ("{lines}", d.segments.len().to_string()),
                        ("{texts}", d.texts.len().to_string()),
                        ("{layers}", d.layers.len().to_string()),
                    ],
                )
            };
            ui.hint(format!("{} · {info}", src.name)).id("plan_info");
            // a PDF of several pages: which one is the plan
            if src.pages > 1 {
                let options: Vec<Opt> = (0..src.pages)
                    .map(|p| {
                        Opt::new(
                            p.to_string(),
                            fill(
                                &t.page_of,
                                &[
                                    ("{n}", (p + 1).to_string()),
                                    ("{of}", src.pages.to_string()),
                                ],
                            ),
                        )
                    })
                    .collect();
                ui.choice("page", &t.page, &src.page.to_string(), options)
                    .hook("floor-page")
                    .on_change(|m, key, cx| {
                        if let Ok(p) = key.parse() {
                            m.read_page(p, cx);
                        }
                    });
            }
        }
    }

    /// Another page of the plan's PDF: read and placed as a plan of its own
    /// (its scale and turn may differ; the floor's rooms stay).
    fn read_page(&mut self, page: usize, cx: &mut Cx<'_, Self>) {
        let Some(r) = self.floor.plan.clone() else {
            return;
        };
        if self.plan.as_ref().is_some_and(|p| p.page == page) {
            return;
        }
        let item = cx.env.app.read(|s| {
            s.projects
                .current()
                .and_then(|p| p.items.iter().find(|i| i.id == r.document).cloned())
        });
        let Some((name, bytes)) = item.and_then(|i| Some((i.name.clone(), i.document_bytes()?)))
        else {
            return;
        };
        let t = &cx.env.locale.zonal_designer.floor;
        self.say(fill(&t.reading, &[("{name}", name.clone())]), Tone::Normal);
        cx.spawn(
            "floor_plan",
            move |job| {
                job.progress(0.2, "plan");
                fp::read_plan(&name, &bytes, Some(page))
            },
            |m, result, cx| match result {
                Ok(src) => {
                    let Some(old) = m.floor.plan.clone() else {
                        return;
                    };
                    let mut r = fp::first_placement(&src.drawing, &old.kind, old.document.clone());
                    r.page = src.page;
                    r.close_gaps = old.close_gaps;
                    r.opacity = old.opacity;
                    m.floor.plan = Some(r);
                    m.plan_of = old.document;
                    m.plan = Some(Arc::new(src));
                    m.kept.finder = None;
                    m.kept.dims = None;
                    m.status = None;
                }
                Err(why) => {
                    let t = &cx.env.locale.zonal_designer.floor;
                    m.say(fill(&t.failed, &[("{error}", why)]), Tone::Error);
                }
            },
        );
    }

    /// A building model opened: which storey becomes the floor.
    fn storeys(&self, ui: &mut Ui<'_, Self>, b: &eulumdat_ifc::Building) {
        let t = &ui.locale().zonal_designer.floor;
        let options: Vec<Opt> = (0..b.storeys.len())
            .filter_map(|s| {
                let n = b.storey_plans(Some(s)).len();
                (n > 0).then(|| Opt::new(s.to_string(), format!("{} ({n})", b.storeys[s].name)))
            })
            .collect();
        let now = b.storey_plans(self.storey).len();
        ui.row(|ui| {
            ui.choice(
                "storey",
                &t.storey,
                &self.storey.map(|s| s.to_string()).unwrap_or_default(),
                options,
            )
            .hook("floor-ifc-storey")
            .on_change(|m, key, _| m.storey = key.parse().ok());
            ui.button("take", fill(&t.take_storey, &[("{n}", now.to_string())]))
                .primary()
                .enabled(now > 0)
                .hook("floor-ifc-take")
                .on_press(|m, cx| m.take_storey(cx.env));
        })
        .wrap()
        .id("ifc");
    }

    /// The plan's scale, turn, texts, opacity, openings and layers.
    fn plan_tools(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.zonal_designer.floor;
        let Some(r) = self.floor.plan.as_ref() else {
            return;
        };
        let picture = self.plan.as_ref().is_some_and(|p| p.drawing.ink.is_some());
        let idle = ui.job("floor_text").is_none();
        ui.row(|ui| {
            ui.value("scale", &t.scale, self.scale_text(env))
                .fact("from", &r.scale_from)
                .hook("floor-scale");
            ui.button("set_scale", &t.set_scale)
                .hook("floor-set-scale")
                .on_press(|m, cx| {
                    m.wip.clear();
                    m.tool = Tool::Scale;
                    let hint = cx.env.locale.zonal_designer.floor.set_scale_hint.clone();
                    m.say(hint, Tone::Normal);
                });
            ui.button("align", &t.align)
                .hook("floor-align")
                .on_press(|m, cx| m.align(cx.env));
            if picture {
                ui.button("read", &t.rd_read)
                    .help(&t.rd_title)
                    .enabled(idle)
                    .hook("floor-read")
                    .on_press(|m, cx| m.read_texts(false, cx));
            }
            ui.slider("opacity", &t.opacity, r.opacity, 0.1..=1.0)
                .step(0.05)
                .on_change(|m, v, _| {
                    if let Some(r) = m.floor.plan.as_mut() {
                        r.opacity = v;
                    }
                });
            ui.number("gaps", &t.close_gaps, r.close_gaps)
                .range(0.0..=6.0)
                .step(0.1)
                .decimals(1)
                .unit("m")
                .hook("floor-gaps")
                .on_change(|m, v, _| {
                    if let Some(r) = m.floor.plan.as_mut() {
                        r.close_gaps = v.clamp(0.0, 6.0);
                    }
                    m.kept.finder = None;
                });
            ui.button("remove_plan", &t.remove_plan)
                .danger()
                .confirm(&t.remove_plan_confirm)
                .hook("floor-remove-plan")
                .on_press(|m, _| m.discard_plan());
        })
        .wrap()
        .id("plan_tools");
        if self.tool == Tool::Scale && self.wip.len() == 2 {
            ui.row(|ui| {
                ui.number("distance", &t.distance_m, self.distance)
                    .range(0.0..=1000.0)
                    .decimals(2)
                    .unit("m")
                    .hook("floor-distance")
                    .on_change(|m, v, _| m.distance = v);
                ui.button("apply", &t.apply)
                    .primary()
                    .enabled(self.distance > 0.0)
                    .hook("floor-scale-apply")
                    .on_press(|m, _| {
                        let d = m.distance;
                        m.apply_scale(d);
                    });
                ui.button("cancel", &t.cancel).on_press(|m, _| {
                    m.wip.clear();
                    m.tool = Tool::None;
                    m.status = None;
                });
            })
            .wrap()
            .id("scale_input");
        }
        if let (Some(src), Some(hidden)) = (&self.plan, self.hidden()) {
            let shown = hidden.iter().filter(|h| !**h).count();
            let title = fill(
                &t.layers,
                &[
                    ("{shown}", shown.to_string()),
                    ("{n}", hidden.len().to_string()),
                ],
            );
            ui.section("layers", title, |ui| {
                ui.grid(220.0, |ui| {
                    for (i, l) in src.drawing.layers.iter().enumerate() {
                        let name = l.name.clone();
                        let default = l.hidden;
                        ui.toggle(
                            &format!("l{i}"),
                            format!("{} ({})", l.name, l.items),
                            !hidden.get(i).copied().unwrap_or(false),
                        )
                        .fact("layer", &l.name)
                        .on_change(move |m, show, _| {
                            if let Some(r) = m.floor.plan.as_mut() {
                                r.hidden_layers.retain(|x| *x != name);
                                r.shown_layers.retain(|x| *x != name);
                                if show && default {
                                    r.shown_layers.push(name.clone());
                                }
                                if !show && !default {
                                    r.hidden_layers.push(name.clone());
                                }
                            }
                            m.kept.finder = None;
                        });
                    }
                })
                .id("list");
            })
            .closed()
            .hook("floor-layers");
        }
    }

    /// Find, pick, draw, clear the rooms; the floor's report.
    fn room_tools(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.zonal_designer.floor;
        let has_plan = self.plan.is_some();
        let has_rooms = !self.floor.rooms.is_empty();
        let finding = ui.job("floor_rooms").is_some();
        let report = ui.resource("report", self.report_key(), |m, env| {
            Resource::text(m.report(env).1)
        });
        let file = format!(
            "floor_{}.pdf",
            self.floor.name.replace(|c: char| !c.is_alphanumeric(), "_")
        );
        ui.row(|ui| {
            ui.button("find", &t.find_rooms)
                .primary()
                .enabled(has_plan && !finding)
                .hook("floor-find")
                .on_press(|m, cx| {
                    m.tool = Tool::None;
                    m.wip.clear();
                    m.find(None, cx);
                });
            let pick = format!(
                "{}{}",
                if self.tool == Tool::Pick { "● " } else { "" },
                t.pick_room
            );
            ui.button("pick", pick)
                .enabled(has_plan)
                .hook("floor-pick")
                .fact("on", self.tool == Tool::Pick)
                .on_press(|m, cx| {
                    m.wip.clear();
                    if m.tool == Tool::Pick {
                        m.tool = Tool::None;
                        m.status = None;
                    } else {
                        m.tool = Tool::Pick;
                        let hint = cx.env.locale.zonal_designer.floor.pick_hint.clone();
                        m.say(hint, Tone::Normal);
                    }
                });
            let draw = format!(
                "{}{}",
                if self.tool == Tool::Draw { "● " } else { "" },
                t.draw_room
            );
            ui.button("draw", draw)
                .hook("floor-draw")
                .fact("on", self.tool == Tool::Draw)
                .on_press(|m, cx| {
                    m.wip.clear();
                    if m.tool == Tool::Draw {
                        m.tool = Tool::None;
                        m.status = None;
                    } else {
                        m.tool = Tool::Draw;
                        let hint = cx.env.locale.zonal_designer.floor.draw_hint.clone();
                        m.say(hint, Tone::Normal);
                    }
                });
            ui.button("clear", &t.clear_rooms)
                .danger()
                .confirm(&t.clear_confirm)
                .enabled(has_rooms)
                .hook("floor-clear")
                .on_press(|m, _| {
                    m.floor.rooms.clear();
                    m.selected = None;
                });
            ui.button("report", &t.pdf)
                .enabled(has_rooms)
                .hook("floor-pdf")
                .on_press(move |_, cx| {
                    cx.effect(Effect::Report {
                        name: file.clone(),
                        typst: report.id.clone(),
                    })
                });
        })
        .wrap()
        .id("room_tools");
    }

    /// The plan with the rooms on it.
    fn plan_view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let world = self.world();
        // the plan's lines are drawn in metres: as wide as 1.2 px on a plan
        // 900 px wide
        let px = world[2].max(world[3] * 1.6) / 900.0;
        let key = key_of(&(
            self.plan.as_ref().map_or(0, |p| Arc::as_ptr(p) as usize),
            format!("{:?}", self.floor.plan),
            world.map(f64::to_bits),
            self.kept.dims.as_ref().map_or(0, |d| d.0),
            self.escape_underlay_key(),
        ));
        let base = ui.resource("base", key, move |m, _| {
            let [x, y, w, h] = world;
            let mut s = format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{x} {y} {w} {h}\" width=\"{:.0}\" height=\"{:.0}\"><rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" fill=\"#f6f7f9\"/>",
                w * 25.0,
                h * 25.0
            );
            if let (Some(src), Some(r)) = (&m.plan, &m.floor.plan) {
                // the written dimensions only when they gave the scale
                let dims = m.dims().filter(|_| r.scale_from.starts_with("dims"));
                s.push_str(&fp::underlay_svg(src, r, dims.as_deref(), px));
            }
            // the floor in emergency mode
            if let Some(map) = m.escape_underlay() {
                s.push_str(&map);
            }
            s.push_str("</svg>");
            Resource::svg(s)
        });
        let t = &env.locale.zonal_designer.floor;
        ui.graphic("plan", world)
            .base(base)
            .overlay(self.overlay())
            .wheel_zoom()
            .claims(Claims::Tap)
            .cursor(if self.tool == Tool::None {
                ""
            } else {
                "crosshair"
            })
            .alt(&t.mode_floor)
            .height(PLAN_HEIGHT)
            .hook("floor-plan")
            .fact("rooms", self.floor.rooms.len())
            .fact("tool", format!("{:?}", self.tool).to_lowercase())
            .fact("points", self.wip.len())
            .on_pointer(|m, p, cx| match p.phase {
                PointerPhase::Tap => m.tap((p.x, p.y), p.px_per_unit, cx),
                PointerPhase::DoubleTap if m.tool == Tool::Draw => m.close_room(cx.env),
                PointerPhase::DoubleTap if m.tool == Tool::Route => m.finish_route(cx.env),
                _ => {}
            });
    }

    /// Every room with its type, size, luminaire and result; the totals.
    fn table(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.zonal_designer.floor;
        if self.floor.rooms.is_empty() {
            ui.hint(&t.no_rooms).id("no_rooms").hook("floor-empty");
            return;
        }
        // (the chosen room's name, type, height and luminaire are changed
        // in its panel under the table)
        let columns = vec![
            Column::new("room", &t.col_room),
            Column::new("type", &t.col_type),
            Column::new("area", &t.col_area).end(),
            Column::new("height", &t.col_height).end(),
            Column::new("luminaire", &t.col_luminaire),
            Column::new("count", &t.col_count).end(),
            Column::new("em", &t.col_em).end(),
            Column::new("u0", &t.col_u0).end(),
            Column::new("power", &t.col_power).end(),
            Column::new("lpd", &t.col_lpd).end(),
        ];
        let mut rows: Vec<Row> = self
            .floor
            .rooms
            .iter()
            .map(|r| {
                let p = r.params();
                let out = self.result(&r.id);
                let s = out.map(|o| &o.summary);
                let icons: String = r
                    .fixtures
                    .iter()
                    .map(|f| fp::fixture_icon(&f.kind))
                    .collect();
                let name = if icons.is_empty() {
                    r.name.clone()
                } else {
                    format!("{} {icons}", r.name)
                };
                let row = Row::new(
                    &r.id,
                    vec![
                        name,
                        p.preset.label().to_string(),
                        format!("{:.1}", r.area()),
                        format!("{:.2}", p.height),
                        luminaire_name(env, r.luminaire.as_deref()),
                        s.map(|s| s.count.to_string()).unwrap_or_default(),
                        s.map(|s| format!("{:.0} / {:.0}", s.achieved, s.target))
                            .unwrap_or_default(),
                        s.and_then(|s| s.uniformity)
                            .map(|u| format!("{u:.2}"))
                            .unwrap_or_default(),
                        s.map(|s| format!("{:.0}", s.watts)).unwrap_or_default(),
                        s.map(|s| format!("{:.2}", s.lpd())).unwrap_or_default(),
                    ],
                );
                match s {
                    Some(s) if !s.meets() => row.tone(Tone::Error),
                    _ => row,
                }
            })
            .collect();
        let tot = self.totals();
        rows.push(
            Row::new(
                "totals",
                vec![
                    t.totals.clone(),
                    String::new(),
                    format!("{:.1}", tot.area),
                    String::new(),
                    String::new(),
                    tot.count.to_string(),
                    if tot.below_target > 0 {
                        format!("✗ {}", tot.below_target)
                    } else {
                        "✓".to_string()
                    },
                    String::new(),
                    format!("{:.0}", tot.watts),
                    format!("{:.2}", tot.lpd()),
                ],
            )
            .tone(Tone::Accent),
        );
        ui.table("rooms", columns, rows)
            .selection(self.selected.iter().cloned().collect())
            .hook("floor-table")
            .fact("rooms", tot.rooms)
            .fact("count", tot.count)
            .fact("watts", format!("{:.0}", tot.watts))
            .fact("below", tot.below_target)
            .on_select(|m, keys, _| {
                m.selected = keys.first().filter(|k| *k != "totals").cloned();
            });
    }

    /// The room chosen: its name, type, height, luminaire; designed in the
    /// designer, removed.
    fn room_detail(&self, ui: &mut Ui<'_, Self>, r: &FloorRoom) {
        let env = ui.env();
        let t = &env.locale.zonal_designer.floor;
        let p = r.params();
        let mut luminaires = vec![Opt::new("", &t.loaded_luminaire)];
        luminaires.extend(env.app.read(|s| {
            s.projects
                .current()
                .map(|p| {
                    p.luminaires()
                        .map(|i| Opt::new(i.id.clone(), i.name.clone()))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        }));
        let id = r.id.clone();
        ui.group("room", |ui| {
            ui.heading(format!("🚪 {}", r.name)).id("title");
            ui.grid(200.0, |ui| {
                let rename = id.clone();
                ui.text("name", &t.col_room, &r.name)
                    .on_change(move |m, v, _| {
                        let v = v.trim();
                        if let (Some(r), false) = (
                            m.floor.rooms.iter_mut().find(|r| r.id == rename),
                            v.is_empty(),
                        ) {
                            r.name = v.to_string();
                        }
                    });
                let retype = id.clone();
                ui.choice(
                    "type",
                    &t.col_type,
                    &p.preset.index().to_string(),
                    RoomPreset::all()
                        .iter()
                        .map(|preset| Opt::new(preset.index().to_string(), preset.label()))
                        .collect(),
                )
                .on_change(move |m, key, _| {
                    let Some(preset) = key
                        .parse::<usize>()
                        .ok()
                        .and_then(|i| RoomPreset::all().iter().find(|p| p.index() == i))
                    else {
                        return;
                    };
                    if let Some(r) = m.floor.rooms.iter_mut().find(|r| r.id == retype) {
                        set_preset(r, *preset);
                    }
                });
                let rehigh = id.clone();
                ui.number("height", &t.col_height, p.height)
                    .range(2.0..=20.0)
                    .step(0.05)
                    .decimals(2)
                    .unit("m")
                    .on_change(move |m, h, _| {
                        if let Some(r) = m.floor.rooms.iter_mut().find(|r| r.id == rehigh) {
                            set_height(r, h);
                        }
                    });
                let relum = id.clone();
                ui.choice(
                    "luminaire",
                    &t.col_luminaire,
                    r.luminaire.as_deref().unwrap_or(""),
                    luminaires,
                )
                .on_change(move |m, key, _| {
                    if let Some(r) = m.floor.rooms.iter_mut().find(|r| r.id == relum) {
                        r.luminaire = (!key.is_empty()).then(|| key.to_string());
                    }
                });
            })
            .id("fields");
            if !r.fixtures.is_empty() {
                let names: Vec<String> = r
                    .fixtures
                    .iter()
                    .map(|f| {
                        format!(
                            "{} {}",
                            fp::fixture_icon(&f.kind),
                            fp::fixture_name(t, &f.kind)
                        )
                    })
                    .collect();
                ui.hint(fill(&t.fx_title, &[("{list}", names.join(", "))]))
                    .id("fixtures")
                    .fact(
                        "kinds",
                        r.fixtures
                            .iter()
                            .map(|f| f.kind.as_str())
                            .collect::<Vec<_>>()
                            .join(","),
                    );
            }
            ui.row(|ui| {
                let design = id.clone();
                ui.button("design", &t.design_room)
                    .primary()
                    .hook("floor-design")
                    .on_press(move |_, cx| {
                        cx.intent_with(intent::DESIGN_ROOM, serde_json::json!({ "room": design }))
                    });
                let remove = id.clone();
                ui.button("remove", format!("🗑 {}", t.remove_room))
                    .danger()
                    .hook("floor-remove")
                    .on_press(move |m, _| {
                        m.floor.rooms.retain(|r| r.id != remove);
                        m.selected = None;
                    });
            })
            .wrap()
            .id("actions");
        })
        .hook("floor-room");
    }

    /// What the report depends on.
    fn report_key(&self) -> u64 {
        key_of(&(
            serde_json::to_string(&self.floor).unwrap_or_default(),
            self.results
                .iter()
                .map(|r| Arc::as_ptr(&r.1) as usize)
                .collect::<Vec<_>>(),
            self.plan.as_ref().map_or(0, |p| Arc::as_ptr(p) as usize),
            self.kept.em.as_ref().map_or(0, |e| e.0),
        ))
    }

    /// The floor's report: its file name and Typst source.
    pub fn report(&self, env: &Env) -> (String, String) {
        let t = &env.locale.zonal_designer.floor;
        let rooms: Vec<fp::ReportRoom<'_>> = self
            .floor
            .rooms
            .iter()
            .map(|r| {
                let out = self.result(&r.id);
                fp::ReportRoom {
                    room: r,
                    luminaire: luminaire_name(env, r.luminaire.as_deref()),
                    summary: out.map(|o| &o.summary),
                    positions: out.map(|o| o.positions.as_slice()).unwrap_or(&[]),
                }
            })
            .collect();
        let underlay = match (&self.plan, &self.floor.plan) {
            (Some(src), Some(r)) => Some(fp::report_underlay(src, r)),
            _ => None,
        };
        let escape = self.report_escape(env);
        fp::report_typst(
            t,
            &self.floor,
            &rooms,
            &self.totals(),
            underlay,
            escape.as_ref(),
        )
    }
}

/// A room's height (its luminaires come down with a lower ceiling).
fn set_height(r: &mut FloorRoom, h: f64) {
    let mut p = r.params();
    p.height = h.clamp(2.0, 20.0);
    p.suspension = p.suspension.min((p.height - p.workplane - 0.3).max(0.0));
    r.design = p.to_query();
}

/// Another type of room: its defaults, the room's height, its fixed
/// luminaires and the designer's other keys kept.
fn set_preset(r: &mut FloorRoom, preset: RoomPreset) {
    let old = r.params();
    let mut p = RoomParams::of_preset(preset);
    p.height = old.height;
    p.suspension = p.suspension.min((old.height - p.workplane - 0.5).max(0.0));
    p.fixed = old.fixed;
    p.rest = old.rest;
    let outline = r.outline.clone();
    r.set_outline(outline, p);
}

#[cfg(test)]
mod tests;
