//! Interior designer: a whole floor.
//!
//! The Interior tab shows one room (the designer as before) or a floor:
//! a plan (DXF, PDF, SVG, a picture or scan, or an IFC storey) under the
//! rooms, its scale and alignment, rooms found between the walls, picked
//! with a click or drawn, and a table with every room's type, height,
//! luminaire and result. "✎ Design" opens a room in the designer (its
//! state is the room's own `#interior?` query); changes go back into the
//! floor. The floor is saved in the project (`ItemKind::Floor`), the plan
//! file as a document of it.
//!
//! Core: `eulumdat_digitize::floorplan` (drawings, scale, rooms) and
//! `eulumdat::zonal::floor` (rooms, designs, totals).

use std::collections::HashMap;
use std::sync::Arc;

use eulumdat::emergency::floor::{auto_layout_floor, Door, FloorInput};
use eulumdat::emergency::{
    evaluate, luminaire_flux_lm, spacing_table, EmergencyLuminaire, EmergencyReport, EmphasisKind,
    EmphasisPoint, EscapeRoute, Limits, PlaceCategory, Settings, Wall,
};
use eulumdat::zonal::floor::{FloorFixture, PlanStretch, PlanText};
use eulumdat::zonal::FloorEmergency;
use eulumdat::zonal::{
    FloorDesign, FloorPlanRef, FloorRoom, FloorTotals, RoomParams, RoomPreset, RoomSummary,
};
use eulumdat::{CuTable, Eulumdat};
use eulumdat_digitize::floorplan::dims::{AxisMap, Fit, Stretch};
use eulumdat_digitize::floorplan::rooms::{FindSettings, RoomError, RoomFinder};
use eulumdat_digitize::floorplan::{self, Drawing, Placement, PlanDimensions, ScaleSource};
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use crate::i18n::use_locale;

/// What the Interior tab shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InteriorMode {
    Room,
    Floor,
}

/// A read plan file (not stored: read again from the project's document).
pub struct PlanSource {
    pub name: String,
    pub drawing: Drawing,
    /// A picture under the plan (scans, pictures): its URL for display.
    pub picture: Option<String>,
}

/// The floor state of the app (kept while other tabs are shown).
#[derive(Clone, Copy)]
pub struct FloorCtx {
    pub mode: RwSignal<InteriorMode>,
    pub floor: RwSignal<Option<FloorDesign>>,
    /// The room open in the designer.
    pub editing: RwSignal<Option<String>>,
    pub plan: RwSignal<Option<Arc<PlanSource>>>,
    /// The floor's item id in the project it was saved in.
    saved_in: StoredValue<Option<String>>,
    generation: StoredValue<u64>,
    /// The floor shown was made or picked by the user: the project's
    /// floors arriving later do not replace it (only a project switch).
    chosen: StoredValue<bool>,
    /// Counts the floors opened from outside (the project menu or editor):
    /// the floor view reads the new one's plan.
    reload: RwSignal<u64>,
}

impl FloorCtx {
    /// Created once by `App`; saves the floor a second after each change.
    pub fn provide() -> Self {
        let ctx = Self {
            mode: RwSignal::new(InteriorMode::Room),
            floor: RwSignal::new(None),
            editing: RwSignal::new(None),
            plan: RwSignal::new(None),
            saved_in: StoredValue::new(None),
            generation: StoredValue::new(0),
            chosen: StoredValue::new(false),
            reload: RwSignal::new(0),
        };
        provide_context(ctx);
        Effect::new(move |prev: Option<Option<String>>| {
            // (an empty floor, no plan and no rooms, is not kept)
            let json = ctx.floor.with(|f| {
                f.as_ref()
                    .filter(|f| f.plan.is_some() || !f.rooms.is_empty())
                    .and_then(|f| serde_json::to_string(f).ok())
            });
            if prev.is_some() && json.is_some() && prev.as_ref() != Some(&json) {
                let generation = ctx.generation.get_value() + 1;
                ctx.generation.set_value(generation);
                let name = ctx
                    .floor
                    .with_untracked(|f| f.as_ref().map(|f| f.name.clone()).unwrap_or_default());
                let body = json.clone().unwrap_or_default();
                set_timeout(
                    move || {
                        if ctx.generation.get_value() == generation {
                            if let Some(pc) = super::projects_ui::ctx() {
                                pc.put_floor(&name, body);
                            }
                        }
                    },
                    std::time::Duration::from_millis(800),
                );
            }
            json
        });
        ctx
    }

    /// Show a saved floor (opened from the project menu or editor) in
    /// place of the one shown.
    pub fn open(&self, f: FloorDesign) {
        self.chosen.set_value(true);
        self.editing.set(None);
        self.plan.set(None);
        self.floor.set(Some(f));
        self.mode.set(InteriorMode::Floor);
        self.reload.update(|v| *v += 1);
    }

    /// The designer wrote its link (`#interior?…`): into the room open.
    pub fn room_designed(&self, hash: &str) {
        let Some(id) = self.editing.get_untracked() else {
            return;
        };
        self.floor.update(|f| {
            if let Some(r) = f
                .as_mut()
                .and_then(|f| f.rooms.iter_mut().find(|r| r.id == id))
            {
                let q = hash
                    .trim_start_matches('#')
                    .trim_start_matches("interior")
                    .trim_start_matches('?');
                if r.design != q {
                    r.set_design(q);
                }
            }
        });
    }
}

pub fn floor_ctx() -> Option<FloorCtx> {
    use_context::<FloorCtx>()
}

fn fill(t: &str, pairs: &[(&str, String)]) -> String {
    pairs
        .iter()
        .fold(t.to_string(), |acc, (k, v)| acc.replace(k, v))
}

fn now() -> f64 {
    js_sys::Date::now()
}

/// A luminaire item's text → its photometry (by file name).
fn luminaire_from(name: &str, content: &str) -> Option<Eulumdat> {
    let n = name.to_lowercase();
    if n.ends_with(".ies") {
        eulumdat::IesParser::parse(content).ok()
    } else if n.ends_with(".xml") {
        eulumdat::atla::xml::parse(content)
            .ok()
            .map(|d| d.to_eulumdat())
    } else if n.ends_with(".json") {
        eulumdat::atla::json::parse(content)
            .ok()
            .map(|d| d.to_eulumdat())
    } else {
        Eulumdat::parse(content).ok()
    }
}

/// The layers hidden: the drawing's defaults with the floor's changes.
fn hidden_of(d: &Drawing, r: &FloorPlanRef) -> Vec<bool> {
    d.layers
        .iter()
        .map(|l| {
            if r.hidden_layers.contains(&l.name) {
                true
            } else if r.shown_layers.contains(&l.name) {
                false
            } else {
                l.hidden
            }
        })
        .collect()
}

fn placement_of(r: &FloorPlanRef) -> Placement {
    Placement {
        metres_per_unit: r.metres_per_unit,
        rotation_deg: r.rotation_deg,
        offset: r.offset,
        stretch: r.stretch.as_ref().map(|st| Stretch {
            x: AxisMap {
                knots: st.x.clone(),
                scale: st.x_scale,
            },
            y: AxisMap {
                knots: st.y.clone(),
                scale: st.y_scale,
            },
        }),
    }
}

/// A fixture's sign on the plan.
fn fixture_icon(kind: &str) -> &'static str {
    match kind {
        "bathtub" => "🛁",
        "shower" => "🚿",
        "toilet" => "🚽",
        "washbasin" | "sink" => "🚰",
        "hob" => "🍳",
        "appliance" => "🧊",
        "worktop" => "▭",
        _ => "·",
    }
}

/// A fixture's name in the UI language.
fn fixture_name(t: &eulumdat_i18n::ZonalFloor, kind: &str) -> String {
    match kind {
        "bathtub" => t.fx_bathtub.clone(),
        "shower" => t.fx_shower.clone(),
        "toilet" => t.fx_toilet.clone(),
        "washbasin" => t.fx_washbasin.clone(),
        "hob" => t.fx_hob.clone(),
        "sink" => t.fx_sink.clone(),
        "worktop" => t.fx_worktop.clone(),
        "appliance" => t.fx_appliance.clone(),
        _ => kind.to_string(),
    }
}

fn plan_stretch(st: &Stretch) -> PlanStretch {
    PlanStretch {
        x: st.x.knots.clone(),
        x_scale: st.x.scale,
        y: st.y.knots.clone(),
        y_scale: st.y.scale,
    }
}

/// The texts read from the picture back into its drawing.
fn with_texts(d: &mut Drawing, texts: &[PlanText]) {
    for t in texts {
        d.add_read_text(&t.text, (t.x0, t.y0, t.x1, t.y1), t.turn);
    }
}

/// "2,97 · 2,97 · 10,48 · 3,60"
fn dims_list(pd: &PlanDimensions) -> String {
    pd.scale
        .as_ref()
        .map(|s| {
            s.used
                .iter()
                .map(|d| d.text.clone())
                .collect::<Vec<_>>()
                .join(" · ")
        })
        .unwrap_or_default()
}

/// A new plan's placement: its scale (else a guess the user corrects),
/// turned to its walls, fitted to 0, 0.
fn first_placement(d: &Drawing, kind: &str, document: String) -> FloorPlanRef {
    let hidden = d.default_hidden();
    let (hint, src) = d.scale_hint(&hidden);
    let (scale, from) = match (hint, src) {
        (Some(m), ScaleSource::Units(u)) => (m, format!("units:{u}")),
        (Some(m), ScaleSource::Note(n)) => (m, format!("note:{n}")),
        (Some(m), ScaleSource::Assumed(u)) => (m, format!("assumed:{u}")),
        _ => {
            // unknown: a sheet at 1:100, a picture 30 m wide, until set
            let guess = match (d.paper_mm, d.extents(&hidden)) {
                (Some(mm), _) => mm * 0.1,
                (None, Some((x0, _, x1, _))) => 30.0 / (x1 - x0).max(1.0),
                _ => 1.0,
            };
            (guess, "unknown".to_string())
        }
    };
    let angle = d.dominant_angle(&hidden).unwrap_or(0.0);
    let rot = if angle.abs() > 0.3 { -angle } else { 0.0 };
    let pl = Placement::fit(d, &hidden, scale, rot);
    FloorPlanRef {
        document,
        kind: kind.to_string(),
        page: 0,
        metres_per_unit: pl.metres_per_unit,
        rotation_deg: pl.rotation_deg,
        offset: pl.offset,
        scale_from: from,
        hidden_layers: Vec::new(),
        shown_layers: Vec::new(),
        close_gaps: 2.5,
        opacity: 0.6,
        texts: Vec::new(),
        stretch: None,
    }
}

/// Read a plan file (bytes) into a drawing; pictures through the browser.
async fn read_plan(name: &str, bytes: &[u8], page: usize) -> Result<PlanSource, String> {
    let lower = name.to_lowercase();
    let mut picture = None;
    let drawing = if lower.ends_with(".dxf") {
        Drawing::from_dxf(bytes).map_err(|e| e.to_string())?
    } else if lower.ends_with(".dwg") {
        return Err(eulumdat_digitize::dxf::DxfError::Dwg.to_string());
    } else if lower.ends_with(".svg") {
        Drawing::from_svg(&String::from_utf8_lossy(bytes))?
    } else if lower.ends_with(".pdf") {
        let f = eulumdat_digitize::pdf::PdfFile::open(bytes).map_err(|e| e.to_string())?;
        let items = f
            .page(page.min(f.page_count().saturating_sub(1)))
            .map_err(|e| e.to_string())?;
        let mut d = Drawing::from_pdf_page(&items);
        if d.segments.len() < 20 {
            // a scan: its largest picture
            if let Some(im) = items
                .images
                .iter()
                .max_by_key(|i| i.width as u64 * i.height as u64)
            {
                if let Some((dec, url)) = super::spd_digitize::decode_page_image(im).await {
                    d.add_picture(
                        &dec.rgba,
                        dec.width,
                        dec.height,
                        4,
                        (im.x0, im.y0, im.x1, im.y1),
                    );
                    picture = Some(url);
                }
            }
        }
        d
    } else {
        let mime = if lower.ends_with(".png") {
            "image/png"
        } else if lower.ends_with(".webp") {
            "image/webp"
        } else {
            "image/jpeg"
        };
        let blob = super::spd_digitize::bytes_blob(bytes, mime)?;
        let (w, h, rgba) = super::spd_digitize::decode_blob(&blob, 6000).await?;
        picture = web_sys::Url::create_object_url_with_blob(&blob).ok();
        Drawing::from_picture(&rgba, w as usize, h as usize, 4)
    };
    Ok(PlanSource {
        name: name.to_string(),
        drawing,
        picture,
    })
}

fn kind_of(name: &str) -> &'static str {
    let l = name.to_lowercase();
    if l.ends_with(".dxf") {
        "dxf"
    } else if l.ends_with(".pdf") {
        "pdf"
    } else if l.ends_with(".svg") {
        "svg"
    } else if l.ends_with(".ifc") || l.ends_with(".ifcx") {
        "ifc"
    } else {
        "picture"
    }
}

/// CRC-32 (IEEE) of `data`.
fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xedb8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
    }
    !c
}

/// A zip of `files` (name, bytes), stored without compression.
fn zip_stored(files: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut out, mut central) = (Vec::new(), Vec::new());
    let le16 = |v: &mut Vec<u8>, x: u16| v.extend_from_slice(&x.to_le_bytes());
    let le32 = |v: &mut Vec<u8>, x: u32| v.extend_from_slice(&x.to_le_bytes());
    for (name, data) in files {
        let (crc, size, off) = (crc32(data), data.len() as u32, out.len() as u32);
        le32(&mut out, 0x0403_4b50);
        for x in [20u16, 0, 0, 0, 0] {
            le16(&mut out, x);
        }
        le32(&mut out, crc);
        le32(&mut out, size);
        le32(&mut out, size);
        le16(&mut out, name.len() as u16);
        le16(&mut out, 0);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);
        le32(&mut central, 0x0201_4b50);
        for x in [20u16, 20, 0, 0, 0, 0] {
            le16(&mut central, x);
        }
        le32(&mut central, crc);
        le32(&mut central, size);
        le32(&mut central, size);
        le16(&mut central, name.len() as u16);
        for x in [0u16, 0, 0, 0] {
            le16(&mut central, x);
        }
        le32(&mut central, 0);
        le32(&mut central, off);
        central.extend_from_slice(name.as_bytes());
    }
    let (cd_off, cd_len) = (out.len() as u32, central.len() as u32);
    out.extend_from_slice(&central);
    le32(&mut out, 0x0605_4b50);
    for x in [0u16, 0, files.len() as u16, files.len() as u16] {
        le16(&mut out, x);
    }
    le32(&mut out, cd_len);
    le32(&mut out, cd_off);
    le16(&mut out, 0);
    out
}

/// Colour of a room on the plan: target met, not met, not computed.
fn status_fill(s: Option<&RoomSummary>) -> &'static str {
    match s {
        Some(s) if s.meets() => "rgba(34, 160, 90, 0.22)",
        Some(_) => "rgba(220, 70, 50, 0.22)",
        None => "rgba(120, 120, 140, 0.18)",
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tool {
    None,
    Pick,
    Draw,
    Scale,
    AlignLine,
    /// Points of an escape route.
    Route,
    /// A point of emphasis (exit, equipment).
    Point(EmphasisKind),
}

/// The floor's emergency lighting, placed and checked.
struct EmOut {
    positions: Vec<(f64, f64, f64)>,
    report: EmergencyReport,
    limits: Limits,
    doors: Vec<Door>,
    walls: Vec<Wall>,
    ldt: Arc<Eulumdat>,
    flux: f64,
    height: f64,
    mf: f64,
}

/// A computed result, compared by identity (a new one is always a change).
#[derive(Clone)]
struct EmMemo(Option<Arc<EmOut>>);

impl PartialEq for EmMemo {
    fn eq(&self, o: &Self) -> bool {
        match (&self.0, &o.0) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }
}

/// The emergency luminaires as the core takes them.
fn em_luminaires(o: &EmOut) -> Vec<EmergencyLuminaire<'_>> {
    o.positions
        .iter()
        .map(|&(x, y, r)| EmergencyLuminaire {
            ldt: &o.ldt,
            flux_lm: o.flux,
            x,
            y,
            height: o.height,
            rotation: r,
            ra: None,
        })
        .collect()
}

/// The Interior tab: a room (the designer) or the whole floor.
#[component]
pub fn InteriorTab(ldc: ReadSignal<Eulumdat>) -> impl IntoView {
    let locale = use_locale();
    let t = move || locale.get().zonal_designer.floor.clone();
    let Some(fc) = floor_ctx() else {
        return view! { <super::zonal_designer::ZonalDesigner ldc=ldc /> }.into_any();
    };
    let back = move |_| {
        fc.editing.set(None);
        super::zonal_designer::set_hash("#interior?floor=1");
    };
    view! {
        <div class="interior-modes" style="display: flex; gap: 6px; align-items: center; margin: 0 0 8px; flex-wrap: wrap;">
            {move || {
                let editing = fc.editing.get();
                let mode = fc.mode.get();
                if let Some(id) = editing.filter(|_| mode == InteriorMode::Floor) {
                    let room = fc.floor.with(|f| f.as_ref().and_then(|f| f.rooms.iter().find(|r| r.id == id).map(|r| r.name.clone()))).unwrap_or_default();
                    let floor = fc.floor.with(|f| f.as_ref().map(|f| f.name.clone())).unwrap_or_default();
                    view! {
                        <button class="btn btn-secondary floor-back" on:click=back>{fill(&t().back_to_floor, &[("{name}", floor)])}</button>
                        <span class="floor-designing" style="font-size: 0.85rem; opacity: 0.8;">{fill(&t().designing, &[("{room}", room)])}</span>
                    }.into_any()
                } else {
                    view! {
                        <button class=move || format!("btn {} interior-mode-room", if fc.mode.get() == InteriorMode::Room { "btn-primary" } else { "btn-secondary" })
                            on:click=move |_| fc.mode.set(InteriorMode::Room)>{t().mode_room}</button>
                        <button class=move || format!("btn {} interior-mode-floor", if fc.mode.get() == InteriorMode::Floor { "btn-primary" } else { "btn-secondary" })
                            on:click=move |_| fc.mode.set(InteriorMode::Floor)>{t().mode_floor}</button>
                    }.into_any()
                }
            }}
        </div>
        {move || {
            let mode = fc.mode.get();
            let editing = fc.editing.get();
            match (mode, editing) {
                (InteriorMode::Floor, None) => view! { <FloorView ldc=ldc /> }.into_any(),
                // keyed by the room: a new designer reads the room's link
                (InteriorMode::Floor, Some(id)) => view! { <div data-room=id><super::zonal_designer::ZonalDesigner ldc=ldc /></div> }.into_any(),
                (InteriorMode::Room, _) => view! { <super::zonal_designer::ZonalDesigner ldc=ldc /> }.into_any(),
            }
        }}
    }
    .into_any()
}

/// The floor: plan, tools, rooms.
#[component]
fn FloorView(ldc: ReadSignal<Eulumdat>) -> impl IntoView {
    let locale = use_locale();
    let t = move || locale.get().zonal_designer.floor.clone();
    let fc = floor_ctx().expect("FloorCtx");
    let projects = super::projects_ui::ctx();
    // the app's hand-overs, taken now: a click handler has no owner to
    // find contexts from (looked up there they are always missing)
    let open_light_scene = use_context::<super::app::OpenLightScene>();
    let open_project_item = use_context::<super::project_editor::OpenProjectItem>();
    let status = RwSignal::new(None::<(bool, String)>);
    let tool = RwSignal::new(Tool::None);
    let wip = RwSignal::new(Vec::<(f64, f64)>::new());
    let selected = RwSignal::new(None::<String>);
    let distance = RwSignal::new(String::new());
    let clear_armed = RwSignal::new(false);
    let pdf_busy = RwSignal::new(false);
    let building = RwSignal::new(None::<Arc<eulumdat_ifc::Building>>);
    let storey = RwSignal::new(None::<usize>);
    let ifc_name = RwSignal::new(String::new());
    // the view: x, y, width, height (m)
    let view_box = RwSignal::new((0.0f64, 0.0f64, 40.0f64, 25.0f64));
    let plan_ref = NodeRef::<leptos::html::Div>::new();
    let drag = StoredValue::new(None::<(f64, f64, (f64, f64, f64, f64), bool)>);
    // escape routes: width and place of the next one, the emergency view
    let route_width = RwSignal::new(2.0f64);
    let route_place = RwSignal::new(PlaceCategory::EscapeCorridor);
    let em_view = RwSignal::new(false);
    let em_t = move || locale.get().zonal_designer.emergency.clone();

    // a floor to show: the project's first, else a new one
    if fc.floor.get_untracked().is_none() {
        let first = projects.and_then(|p| p.floors().into_iter().next());
        let f = first
            .and_then(|(_, _, json)| serde_json::from_str::<FloorDesign>(&json).ok())
            .unwrap_or_else(|| {
                FloorDesign::new(
                    &format!("{:x}", now() as u64),
                    &fill(&t().default_name, &[("{n}", "1".into())]),
                )
            });
        fc.floor.set(Some(f));
    }
    // its plan, read again from the project's document
    let load_plan_of_floor = move || {
        let Some(r) = fc
            .floor
            .with_untracked(|f| f.as_ref().and_then(|f| f.plan.clone()))
        else {
            fc.plan.set(None);
            return;
        };
        if r.kind == "ifc" || fc.plan.with_untracked(|p| p.is_some()) {
            return;
        }
        let Some(item) = projects.and_then(|p| p.item(&r.document)) else {
            return;
        };
        let Some(bytes) = item.document_bytes() else {
            return;
        };
        let name = item.name.clone();
        leptos::task::spawn_local(async move {
            match read_plan(&name, &bytes, r.page).await {
                Ok(mut src) => {
                    with_texts(&mut src.drawing, &r.texts);
                    fc.plan.set(Some(Arc::new(src)))
                }
                Err(e) => status.set(Some((true, e))),
            }
        });
    };
    load_plan_of_floor();

    // ── derived ───────────────────────────────────────────────────────
    let plan_ref_of = move || fc.floor.with(|f| f.as_ref().and_then(|f| f.plan.clone()));
    let hidden = Memo::new(move |_| {
        let r = plan_ref_of()?;
        fc.plan
            .with(|p| p.as_ref().map(|p| hidden_of(&p.drawing, &r)))
    });
    let placement = Memo::new(move |_| plan_ref_of().map(|r| placement_of(&r)));
    // the dimensions written on the plan (its own texts, or those read)
    let plan_dims = Memo::new(move |_| {
        fc.plan
            .with(|p| p.as_ref().map(|p| Arc::new(p.drawing.dimensions())))
    });
    // the room finder for the current plan / placement / layers
    let finder_cache = StoredValue::new(None::<(String, Arc<RoomFinder>)>);
    let finder = move || -> Result<Arc<RoomFinder>, String> {
        let src = fc.plan.get_untracked().ok_or_else(|| t().no_rooms)?;
        let r = fc
            .floor
            .with_untracked(|f| f.as_ref().and_then(|f| f.plan.clone()))
            .ok_or_else(|| t().no_rooms)?;
        let hid = hidden_of(&src.drawing, &r);
        let key = format!(
            "{:p}|{}|{}|{:?}|{:?}|{}|{:?}",
            Arc::as_ptr(&src),
            r.metres_per_unit,
            r.rotation_deg,
            r.offset,
            hid,
            r.close_gaps,
            r.stretch
        );
        if let Some((k, f)) = finder_cache.get_value() {
            if k == key {
                return Ok(f);
            }
        }
        let mut s = FindSettings::new(hid);
        s.close_gaps = r.close_gaps;
        // dimension lines are no walls
        if let Some(d) = plan_dims.get_untracked() {
            s.ignore = d.ignore.clone();
        }
        let f = Arc::new(RoomFinder::new(&src.drawing, &placement_of(&r), &s)?);
        finder_cache.set_value(Some((key, f.clone())));
        Ok(f)
    };
    // the drawing in floor metres
    let underlay = Memo::new(move |_| {
        let (Some(r), Some(hid), Some(pl)) = (plan_ref_of(), hidden.get(), placement.get()) else {
            return String::new();
        };
        fc.plan.with(|p| {
            let Some(p) = p else { return String::new() };
            let mut s = floorplan::underlay_svg(&p.drawing, &pl, &hid, "#5b6472");
            if let (Some(url), Some(ink)) = (&p.picture, &p.drawing.ink) {
                let (x0, y0, x1, y1) = ink.frame;
                let pic = match &pl.stretch {
                    None => format!(
                        "<g transform=\"translate({} {}) rotate({}) scale({})\"><image href=\"{url}\" x=\"{x0}\" y=\"{y0}\" width=\"{}\" height=\"{}\" preserveAspectRatio=\"none\"/></g>",
                        pl.offset.0, pl.offset.1, pl.rotation_deg, pl.metres_per_unit, x1 - x0, y1 - y0
                    ),
                    // not to scale: the picture in tiles between the knots,
                    // each stretched to its metres
                    Some(st) => {
                        let cuts = |m: &AxisMap, a: f64, b: f64| {
                            let mut v = vec![a.min(b)];
                            v.extend(m.knots.iter().map(|k| k.0).filter(|&u| u > a.min(b) && u < a.max(b)));
                            v.push(a.max(b));
                            v
                        };
                        let (xs, ys) = (cuts(&st.x, x0, x1), cuts(&st.y, y0, y1));
                        let mut g = format!(
                            "<g transform=\"translate({} {}) rotate({})\">",
                            pl.offset.0, pl.offset.1, pl.rotation_deg
                        );
                        for wy in ys.windows(2) {
                            for wx in xs.windows(2) {
                                let (mx0, mx1) = (st.x.metres(wx[0]), st.x.metres(wx[1]));
                                let (my0, my1) = (st.y.metres(wy[0]), st.y.metres(wy[1]));
                                g.push_str(&format!(
                                    "<svg x=\"{mx0}\" y=\"{my0}\" width=\"{}\" height=\"{}\" viewBox=\"{} {} {} {}\" preserveAspectRatio=\"none\" overflow=\"hidden\"><image href=\"{url}\" x=\"{x0}\" y=\"{y0}\" width=\"{}\" height=\"{}\" preserveAspectRatio=\"none\"/></svg>",
                                    mx1 - mx0, my1 - my0, wx[0], wy[0], wx[1] - wx[0], wy[1] - wy[0], x1 - x0, y1 - y0
                                ));
                            }
                        }
                        g.push_str("</g>");
                        g
                    }
                };
                s.insert_str(0, &pic);
            }
            // the dimensions read, to check them
            if let Some(dm) = plan_dims.get() {
                if let Some(sc) = &dm.scale {
                    for d in &sc.used {
                        let (a, b) = if d.along_x {
                            (pl.apply((d.from, d.at)), pl.apply((d.to, d.at)))
                        } else {
                            (pl.apply((d.at, d.from)), pl.apply((d.at, d.to)))
                        };
                        s.push_str(&format!(
                            "<g class=\"floor-dim\" data-text=\"{}\"><line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"#16a34a\" stroke-width=\"3\" vector-effect=\"non-scaling-stroke\" opacity=\"0.8\"/></g>",
                            d.text, a.0, a.1, b.0, b.1
                        ));
                    }
                }
            }
            format!("<g class=\"floor-underlay\" opacity=\"{}\">{s}</g>", r.opacity)
        })
    });
    // corners to snap to (drawn walls' ends, rooms' corners)
    let snap_points = Memo::new(move |_| {
        let mut pts: Vec<(f64, f64)> = Vec::new();
        if let (Some(hid), Some(pl)) = (hidden.get(), placement.get()) {
            fc.plan.with(|p| {
                if let Some(p) = p {
                    for s in p
                        .drawing
                        .segments
                        .iter()
                        .filter(|s| !hid.get(s.layer).copied().unwrap_or(false))
                        .take(60_000)
                    {
                        pts.push(pl.apply(s.a));
                        pts.push(pl.apply(s.b));
                    }
                }
            });
        }
        fc.floor.with(|f| {
            if let Some(f) = f {
                for r in &f.rooms {
                    pts.extend(r.outline.iter().copied());
                }
            }
        });
        pts
    });

    // luminaires: the loaded one, the project's (parsed once)
    let loaded = Memo::new(move |_| {
        let l = ldc.get();
        let cu = CuTable::calculate(&l);
        Arc::new((l, cu))
    });
    let lum_cache = StoredValue::new(HashMap::<String, Option<Arc<(Eulumdat, CuTable)>>>::new());
    let luminaire = move |id: &Option<String>| -> Arc<(Eulumdat, CuTable)> {
        let Some(id) = id else { return loaded.get() };
        if let Some(Some(hit)) = lum_cache.with_value(|c| c.get(id).cloned()) {
            return hit;
        }
        let parsed = projects
            .and_then(|p| p.item(id))
            .and_then(|it| luminaire_from(&it.name, &it.content))
            .map(|l| {
                let cu = CuTable::calculate(&l);
                Arc::new((l, cu))
            });
        lum_cache.update_value(|c| {
            c.insert(id.clone(), parsed.clone());
        });
        parsed.unwrap_or_else(|| loaded.get())
    };
    // every room computed: (id, summary, luminaire positions in floor m)
    let results = Memo::new(move |_| {
        let rooms = fc
            .floor
            .with(|f| f.as_ref().map(|f| f.rooms.clone()).unwrap_or_default());
        rooms
            .iter()
            .map(|r| {
                let lum = luminaire(&r.luminaire);
                let p = r.params();
                let zr = p.compute(&lum.0, &lum.1, true);
                let (ox, oy) = r.origin();
                let pos: Vec<(f64, f64)> = zr
                    .layout
                    .positions()
                    .iter()
                    .map(|&(x, y)| (x + ox, y + oy))
                    .collect();
                (r.id.clone(), RoomSummary::of(&p, &zr), pos)
            })
            .collect::<Vec<_>>()
    });
    // the floor's emergency lighting: placed and checked when its routes,
    // points, settings or rooms change (not for a renamed room)
    let em_cache = StoredValue::new(None::<(String, Arc<EmOut>)>);
    let em = Memo::new(move |_| {
        let Some(f) = fc.floor.get() else {
            return EmMemo(None);
        };
        let Some(e) = f
            .emergency
            .clone()
            .filter(|e| !e.routes.is_empty() || !e.points.is_empty())
        else {
            return EmMemo(None);
        };
        let ldt: Arc<Eulumdat> = match e.luminaire.as_str() {
            "route" | "open" => match super::zonal_emergency::demo_ldt(&e.luminaire) {
                Some(l) => l,
                None => return EmMemo(None),
            },
            "loaded" => Arc::new(loaded.get().0.clone()),
            id => Arc::new(luminaire(&Some(id.to_string())).0.clone()),
        };
        let key = format!(
            "{}|{}|{}|{:?}|{}",
            serde_json::to_string(&e).unwrap_or_default(),
            f.height,
            ldt.luminaire_name,
            f.doors,
            f.rooms
                .iter()
                .map(|r| format!("{:?}{}", r.outline, r.params().preset.index()))
                .collect::<String>()
        );
        if let Some((k, out)) = em_cache.get_value() {
            if k == key {
                return EmMemo(Some(out));
            }
        }
        let limits = Limits::by_id(&e.standard).unwrap_or_else(Limits::en1838);
        let settings = Settings {
            maintenance_factor: e.maintenance_factor,
            ..Settings::default()
        };
        let flux = e.flux_lm.unwrap_or_else(|| luminaire_flux_lm(&ldt));
        let height = e.height.unwrap_or(f.height);
        let width = e.routes.iter().map(|r| r.width).fold(1.0, f64::max);
        let Some(row) = spacing_table(&ldt, flux, &[height], width, &limits, &settings)
            .into_iter()
            .next()
        else {
            return EmMemo(None);
        };
        let (walls, doors) = f.walls_and_doors();
        let areas = f.emergency_areas();
        let input = FloorInput {
            ldt: &ldt,
            flux_lm: flux,
            height,
            ra: None,
            spacing: &row,
            routes: &e.routes,
            areas: &areas,
            walls: &walls,
            points: &e.points,
        };
        let positions = auto_layout_floor(&input, &limits, &settings);
        let report = evaluate(&input.plan(&limits, &positions), &limits, &settings);
        let out = Arc::new(EmOut {
            positions,
            report,
            limits,
            doors,
            walls,
            ldt: ldt.clone(),
            flux,
            height,
            mf: e.maintenance_factor,
        });
        em_cache.set_value(Some((key, out.clone())));
        EmMemo(Some(out))
    });
    // the floor in emergency mode (false colours), when shown
    let em_grid = Memo::new(move |_| {
        if !em_view.get() {
            return None;
        }
        let out = em.get().0?;
        let outlines: Vec<Vec<(f64, f64)>> = fc.floor.with_untracked(|f| {
            f.as_ref()
                .map(|f| f.rooms.iter().map(|r| r.outline.clone()).collect())
        })?;
        let lums = em_luminaires(&out);
        Some(eulumdat::emergency::floor_grid_with(
            &lums, &out.walls, &outlines, 0.25, out.mf,
        ))
    });
    let update_em = move |f: &dyn Fn(&mut FloorEmergency)| {
        fc.floor.update(|fl| {
            if let Some(fl) = fl.as_mut() {
                let e = fl.emergency.get_or_insert_with(|| {
                    FloorEmergency::new(&super::zonal_emergency::default_standard(
                        &locale.get_untracked().meta.code,
                    ))
                });
                f(e);
            }
        });
    };
    let totals = Memo::new(move |_| {
        results.with(|v| FloorTotals::of(&v.iter().map(|r| r.1.clone()).collect::<Vec<_>>()))
    });

    // fit the view to the plan and rooms
    let fit_view = move || {
        let mut b = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        let mut add = |p: (f64, f64)| b = (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1));
        if let (Some(pl), Some(hid)) = (placement.get_untracked(), hidden.get_untracked()) {
            fc.plan.with_untracked(|p| {
                if let Some((x0, y0, x1, y1)) = p.as_ref().and_then(|p| p.drawing.extents(&hid)) {
                    for c in [(x0, y0), (x1, y0), (x1, y1), (x0, y1)] {
                        add(pl.apply(c));
                    }
                }
            });
        }
        fc.floor.with_untracked(|f| {
            for r in f.iter().flat_map(|f| f.rooms.iter()) {
                r.outline.iter().for_each(|p| add(*p));
            }
        });
        if b.0 < b.2 {
            let m = ((b.2 - b.0).max(b.3 - b.1) * 0.04).max(0.5);
            view_box.set((b.0 - m, b.1 - m, b.2 - b.0 + 2.0 * m, b.3 - b.1 + 2.0 * m));
        }
    };
    Effect::new(move |prev: Option<bool>| {
        let has = fc.plan.with(|p| p.is_some())
            || fc
                .floor
                .with(|f| f.as_ref().is_some_and(|f| !f.rooms.is_empty()));
        if has && prev != Some(true) {
            fit_view();
        }
        has
    });

    // a floor opened from the project menu or editor: its plan read again
    Effect::new(move |prev: Option<u64>| {
        let n = fc.reload.get();
        if prev.is_some_and(|p| p != n) {
            finder_cache.set_value(None);
            lum_cache.update_value(|c| c.clear());
            status.set(None);
            load_plan_of_floor();
            fit_view();
        }
        n
    });

    // the project's floors arrive from the browser's storage after the page
    // starts, or another project is chosen: show its first floor, unless
    // the one shown is one of them or is being worked on
    Effect::new(move |prev: Option<String>| {
        let pid = projects.map(|p| p.current_id.get()).unwrap_or_default();
        let list = projects.map(|p| p.floors()).unwrap_or_default();
        let cur = fc.floor.get_untracked();
        let known = cur
            .as_ref()
            .is_some_and(|f| list.iter().any(|x| x.0 == format!("floor-{}", f.id)));
        let pristine = cur
            .as_ref()
            .is_none_or(|f| f.rooms.is_empty() && f.plan.is_none());
        // (leaving the Demo is no switch: a project starts with what was
        // done there, this floor included)
        let switched = prev
            .as_ref()
            .is_some_and(|p| *p != pid && p != crate::projects::DEMO_ID);
        if !known && ((pristine && !fc.chosen.get_value()) || switched) {
            fc.chosen.set_value(false);
            if let Some(f) = list
                .first()
                .and_then(|(_, _, json)| serde_json::from_str::<FloorDesign>(json).ok())
                .filter(|f| cur.as_ref().map(|c| &c.id) != Some(&f.id))
            {
                fc.plan.set(None);
                fc.editing.set(None);
                finder_cache.set_value(None);
                lum_cache.update_value(|c| c.clear());
                fc.floor.set(Some(f));
                load_plan_of_floor();
            } else if switched && !pristine {
                // another project without floors: a new one there
                fc.plan.set(None);
                fc.floor.set(Some(FloorDesign::new(
                    &format!("{:x}", now() as u64),
                    &fill(&t().default_name, &[("{n}", "1".into())]),
                )));
            }
        }
        pid
    });

    // ── changing the floor ────────────────────────────────────────────
    let update_plan_ref = move |f: &dyn Fn(&mut FloorPlanRef)| {
        fc.floor.update(|fl| {
            if let Some(r) = fl.as_mut().and_then(|fl| fl.plan.as_mut()) {
                f(r);
            }
        });
    };
    // a new placement: the rooms already found move with the drawing
    let replace_placement = move |new: Placement, from: Option<String>| {
        let Some(old) = placement.get_untracked() else {
            return;
        };
        fc.floor.update(|fl| {
            let Some(fl) = fl.as_mut() else { return };
            for r in &mut fl.rooms {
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
            if let Some(r) = fl.plan.as_mut() {
                r.metres_per_unit = new.metres_per_unit;
                r.rotation_deg = new.rotation_deg;
                r.offset = new.offset;
                r.stretch = new.stretch.as_ref().map(plan_stretch);
                if let Some(f) = from {
                    r.scale_from = f;
                }
            }
        });
        finder_cache.set_value(None);
    };
    let add_rooms = move |found: Vec<eulumdat_digitize::floorplan::rooms::RoomOutline>| {
        let mut added = 0;
        fc.floor.update(|fl| {
            let Some(fl) = fl.as_mut() else { return };
            for r in found {
                // not where a room is already
                let (cx, cy) = r
                    .polygon
                    .iter()
                    .fold((0.0, 0.0), |a, p| (a.0 + p.0, a.1 + p.1));
                let c = (cx / r.polygon.len() as f64, cy / r.polygon.len() as f64);
                if fl
                    .rooms
                    .iter()
                    .any(|o| floorplan::rooms::inside(&o.outline, c))
                {
                    continue;
                }
                let id = fl.next_room_id();
                let n = fl.rooms.len() + 1;
                let name = r
                    .name
                    .clone()
                    .unwrap_or_else(|| fill(&t().unnamed, &[("{n}", n.to_string())]));
                let height = r.stated_height.unwrap_or(fl.height);
                let fixtures = r
                    .fixtures
                    .iter()
                    .map(|f| FloorFixture {
                        kind: f.kind.id().to_string(),
                        outline: f.polygon.clone(),
                    })
                    .collect();
                fl.rooms.push(FloorRoom::with_fixtures(
                    &id, &name, r.polygon, height, fixtures,
                ));
                added += 1;
            }
        });
        added
    };
    let find_all = move |_| {
        tool.set(Tool::None);
        match finder() {
            Ok(f) => {
                let n = add_rooms(f.all_rooms());
                status.set(Some((
                    n == 0,
                    if n == 0 {
                        t().none_found
                    } else {
                        fill(&t().found, &[("{n}", n.to_string())])
                    },
                )));
                fit_view();
            }
            Err(e) => status.set(Some((true, e))),
        }
    };

    // opening a plan file
    // ── a picture plan's texts (text recognition) and its dimensions ──
    let reading_texts = RwSignal::new(false);
    // the scale (or stretch) the dimensions give, applied: their count
    let use_dimensions = move || -> Option<usize> {
        let (Some(old), Some(src), Some(dm)) = (
            placement.get_untracked(),
            fc.plan.get_untracked(),
            plan_dims.get_untracked(),
        ) else {
            return None;
        };
        let sc = dm.scale.as_ref()?;
        let hid = hidden.get_untracked().unwrap_or_default();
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
        replace_placement(new, Some(from));
        fit_view();
        Some(n)
    };
    // `auto`: on opening (the dimensions only when the scale is not known)
    let read_texts = move |auto: bool| {
        let Some(src) = fc.plan.get_untracked() else {
            return;
        };
        if src.drawing.ink.is_none() || reading_texts.get_untracked() {
            return;
        }
        reading_texts.set(true);
        leptos::task::spawn_local(async move {
            status.set(Some((false, t().rd_loading)));
            super::spd_digitize::pause(30).await;
            let ocr = match super::spd_digitize::ocr_models().await {
                Ok(o) => o,
                Err(e) => {
                    status.set(Some((true, fill(&t().failed, &[("{error}", e)]))));
                    reading_texts.set(false);
                    return;
                }
            };
            status.set(Some((false, t().rd_reading)));
            super::spd_digitize::pause(60).await;
            let t0 = now();
            let Some(ink) = src.drawing.ink.as_ref() else {
                reading_texts.set(false);
                return;
            };
            let rgb: Vec<u8> = ink.grey.iter().flat_map(|&g| [g, g, g]).collect();
            let read = ocr.read_large(
                eulumdat_digitize::ocr::Picture {
                    data: &rgb,
                    width: ink.width,
                    height: ink.height,
                    channels: 3,
                },
                |_, _| {},
            );
            drop(rgb);
            let lines = match read {
                Ok(l) => l,
                Err(e) => {
                    status.set(Some((true, fill(&t().failed, &[("{error}", e)]))));
                    reading_texts.set(false);
                    return;
                }
            };
            // pixels → drawing units (a scanned page's picture has a frame)
            let (fx0, fy0, fx1, fy1) = ink.frame;
            let (ux, uy) = (
                (fx1 - fx0) / ink.width as f64,
                (fy1 - fy0) / ink.height as f64,
            );
            let texts: Vec<PlanText> = lines
                .iter()
                .map(|l| PlanText {
                    text: l.text.clone(),
                    x0: fx0 + l.x0 as f64 * ux,
                    y0: fy0 + l.y0 as f64 * uy,
                    x1: fx0 + l.x1 as f64 * ux,
                    y1: fy0 + l.y1 as f64 * uy,
                    turn: l.turn,
                })
                .collect();
            let mut drawing = src.drawing.clone();
            drawing.texts.retain(|l| !l.read);
            with_texts(&mut drawing, &texts);
            let n = texts.len();
            update_plan_ref(&move |r| r.texts = texts.clone());
            fc.plan.set(Some(Arc::new(PlanSource {
                name: src.name.clone(),
                drawing,
                picture: src.picture.clone(),
            })));
            finder_cache.set_value(None);
            let tx = t();
            let mut msg = fill(
                &tx.rd_done,
                &[
                    ("{n}", n.to_string()),
                    ("{s}", format!("{:.1}", (now() - t0) / 1000.0)),
                ],
            );
            let known = fc.floor.with_untracked(|f| {
                f.as_ref()
                    .and_then(|f| f.plan.as_ref())
                    .is_some_and(|r| r.scale_from != "unknown")
            });
            let found = plan_dims
                .get_untracked()
                .and_then(|d| d.scale.as_ref().map(|_| dims_list(&d)));
            match found {
                Some(list) => {
                    if !(auto && known) {
                        if let Some(k) = use_dimensions() {
                            msg.push_str(" · ");
                            msg.push_str(&fill(
                                &tx.rd_dims,
                                &[("{n}", k.to_string()), ("{list}", list)],
                            ));
                        }
                    }
                }
                None => {
                    msg.push_str(" · ");
                    msg.push_str(&tx.rd_no_dims);
                }
            }
            status.set(Some((false, msg)));
            reading_texts.set(false);
        });
    };
    let ocr_auto = || {
        web_sys::window()
            .and_then(|w| w.local_storage().ok().flatten())
            .and_then(|s| s.get_item(super::spd_digitize::OCR_AUTO_KEY).ok().flatten())
            .as_deref()
            == Some("1")
    };

    let on_file = move |ev: leptos::ev::Event| {
        let input: web_sys::HtmlInputElement = event_target(&ev);
        let Some(file) = input.files().and_then(|f| f.get(0)) else {
            return;
        };
        input.set_value("");
        let name = file.name();
        status.set(Some((
            false,
            fill(&t().reading, &[("{name}", name.clone())]),
        )));
        leptos::task::spawn_local(async move {
            let gf: gloo_file::File = file.into();
            let Ok(bytes) = gloo_file::futures::read_as_bytes(&gf).await else {
                status.set(Some((
                    true,
                    fill(&t().failed, &[("{error}", "read".into())]),
                )));
                return;
            };
            if kind_of(&name) == "ifc" {
                let text = String::from_utf8_lossy(&bytes).to_string();
                match eulumdat_ifc::Building::parse(&text) {
                    Ok(b) => {
                        let first =
                            (0..b.storeys.len()).find(|&s| !b.storey_plans(Some(s)).is_empty());
                        storey.set(first);
                        ifc_name.set(name.clone());
                        building.set(Some(Arc::new(b)));
                        status.set(None);
                    }
                    Err(e) => status.set(Some((true, fill(&t().failed, &[("{error}", e)])))),
                }
                return;
            }
            match read_plan(&name, &bytes, 0).await {
                Ok(src) => {
                    let doc = projects.and_then(|p| {
                        p.ensure_project();
                        p.keep_document(&name, &bytes)
                    });
                    let r = first_placement(&src.drawing, kind_of(&name), doc.unwrap_or_default());
                    let note = src.drawing.notes.join("; ");
                    let picture = src.drawing.ink.is_some();
                    let unknown = r.scale_from == "unknown";
                    fc.plan.set(Some(Arc::new(src)));
                    fc.floor.update(|f| {
                        if let Some(f) = f.as_mut() {
                            f.plan = Some(r);
                        }
                    });
                    finder_cache.set_value(None);
                    status.set((!note.is_empty()).then_some((false, note)));
                    fit_view();
                    // a picture: its texts (names, dimensions) read now when
                    // the text recognition is switched on, else a hint
                    if picture {
                        if ocr_auto() {
                            read_texts(true);
                        } else if unknown {
                            status.set(Some((false, t().rd_hint)));
                        }
                    }
                }
                Err(e) => status.set(Some((true, fill(&t().failed, &[("{error}", e)])))),
            }
        });
    };
    let take_storey = move |_| {
        let (Some(b), s) = (building.get_untracked(), storey.get_untracked()) else {
            return;
        };
        let plans = b.storey_plans(s);
        // their photometries into the project, once each
        let mut items: HashMap<usize, String> = HashMap::new();
        if let Some(p) = projects {
            p.ensure_project();
            let base = ifc_name.get_untracked();
            let base = base
                .trim_end_matches(".ifc")
                .trim_end_matches(".IFC")
                .to_string();
            for sr in &plans {
                for l in sr.plan.luminaires.iter().filter(|l| !l.emergency) {
                    if let Some(ph) = l.photometry.filter(|ph| !items.contains_key(ph)) {
                        let phot = &b.photometries[ph];
                        let id = p.add_kept(
                            &format!("{base} · {}.ldt", phot.name.trim()),
                            phot.ldt.clone(),
                            crate::projects::ItemKind::Luminaire,
                        );
                        items.insert(ph, id);
                    }
                }
            }
        }
        let mut f = FloorDesign::new(
            &format!("{:x}", now() as u64),
            &b.storeys
                .get(s.unwrap_or(0))
                .map(|st| st.name.clone())
                .unwrap_or_else(|| ifc_name.get_untracked()),
        );
        for sr in &plans {
            let outline: Vec<(f64, f64)> = sr
                .plan
                .outline
                .iter()
                .map(|&(x, y)| (x + sr.offset.0, y + sr.offset.1))
                .collect();
            let id = f.next_room_id();
            let mut room = FloorRoom::new(&id, &sr.plan.name, outline, sr.plan.height.max(2.0));
            let normal: Vec<_> = sr.plan.luminaires.iter().filter(|l| !l.emergency).collect();
            if !normal.is_empty() {
                let mut p = room.params();
                p.fixed = Some(normal.iter().map(|l| (l.x, l.y)).collect());
                let mut z: Vec<f64> = normal.iter().map(|l| l.z).collect();
                z.sort_by(f64::total_cmp);
                p.suspension = (sr.plan.height - z[z.len() / 2]).max(0.0);
                room.design = p.to_query();
                // the most used photometry of the room
                let mut counts: HashMap<usize, usize> = HashMap::new();
                for l in &normal {
                    if let Some(ph) = l.photometry {
                        *counts.entry(ph).or_default() += 1;
                    }
                }
                room.luminaire = counts
                    .into_iter()
                    .max_by_key(|c| c.1)
                    .and_then(|(ph, _)| items.get(&ph).cloned());
            }
            f.rooms.push(room);
        }
        // its doors (light passes them) and exits (points of emphasis)
        let mut exits: Vec<EmphasisPoint> = Vec::new();
        for sr in &plans {
            for d in &sr.plan.doors {
                let c = (d.x + sr.offset.0, d.y + sr.offset.1);
                if !f.doors.iter().any(|o| (o.0 - c.0).hypot(o.1 - c.1) < 0.3) {
                    f.doors.push(c);
                }
                if d.exit && !exits.iter().any(|o| (o.x - c.0).hypot(o.y - c.1) < 0.3) {
                    let room: Vec<(f64, f64)> = sr
                        .plan
                        .outline
                        .iter()
                        .map(|&(x, y)| (x + sr.offset.0, y + sr.offset.1))
                        .collect();
                    let facing = super::zonal_emergency::facing_from_walls(&room, c.0, c.1)
                        .rem_euclid(360.0);
                    exits.push(EmphasisPoint {
                        kind: EmphasisKind::Exit,
                        x: c.0,
                        y: c.1,
                        z: None,
                        facing: Some(facing),
                    });
                }
            }
        }
        if !exits.is_empty() {
            let mut e = FloorEmergency::new(&super::zonal_emergency::default_standard(
                &locale.get_untracked().meta.code,
            ));
            e.points = exits;
            f.emergency = Some(e);
        }
        f.plan = Some(FloorPlanRef {
            document: String::new(),
            kind: "ifc".into(),
            page: 0,
            metres_per_unit: 1.0,
            rotation_deg: 0.0,
            offset: (0.0, 0.0),
            scale_from: "units:m".into(),
            hidden_layers: Vec::new(),
            shown_layers: Vec::new(),
            close_gaps: 2.5,
            opacity: 0.6,
            texts: Vec::new(),
            stretch: None,
        });
        fc.plan.set(None);
        lum_cache.update_value(|c| c.clear());
        fc.floor.set(Some(f));
        building.set(None);
        status.set(Some((
            false,
            fill(&t().found, &[("{n}", plans.len().to_string())]),
        )));
        fit_view();
    };

    // ── the plan's pointer ────────────────────────────────────────────
    let to_floor = move |cx: f64, cy: f64| -> Option<(f64, f64)> {
        let el: web_sys::Element = plan_ref.get_untracked()?.into();
        let (vx, vy, vw, vh) = view_box.get_untracked();
        let p = super::plan_drag::viewbox_point(&el, cx, cy, vw, vh)?;
        Some((vx + p.0, vy + p.1))
    };
    let metres_per_px = move || -> f64 {
        let Some(el) = plan_ref.get_untracked() else {
            return 0.05;
        };
        let el: web_sys::Element = el.into();
        let w = el.get_bounding_client_rect().width().max(1.0);
        let (_, _, vw, vh) = view_box.get_untracked();
        let h = el.get_bounding_client_rect().height().max(1.0);
        (vw / w).max(vh / h)
    };
    let snap = move |p: (f64, f64)| -> (f64, f64) {
        let max = 10.0 * metres_per_px();
        snap_points.with_untracked(|pts| {
            pts.iter()
                .map(|q| (*q, (q.0 - p.0).hypot(q.1 - p.1)))
                .filter(|(_, d)| *d <= max)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(q, _)| q)
                .unwrap_or(p)
        })
    };
    let finish_route = move || {
        let pts = wip.get_untracked();
        wip.set(Vec::new());
        tool.set(Tool::None);
        if pts.len() < 2 {
            return;
        }
        let (w, place) = (route_width.get_untracked(), route_place.get_untracked());
        update_em(&move |e| {
            let n = e.routes.len() + 1;
            e.routes.push(EscapeRoute {
                name: n.to_string(),
                path: pts.clone(),
                width: w,
                place,
            })
        });
    };
    let click_at = move |p: (f64, f64)| match tool.get_untracked() {
        Tool::Pick => match finder() {
            Ok(f) => match f.room_at(p) {
                Ok(r) if r.hatched => status.set(Some((true, t().room_hatched))),
                Ok(r) => {
                    let n = add_rooms(vec![r]);
                    if n > 0 {
                        status.set(Some((false, fill(&t().found, &[("{n}", "1".into())]))));
                    }
                }
                Err(e) => status.set(Some((
                    true,
                    match e {
                        RoomError::Open => t().room_open,
                        RoomError::TooSmall => t().room_small,
                        RoomError::OnWall => t().on_wall,
                        RoomError::Outside => t().outside,
                    },
                ))),
            },
            Err(e) => status.set(Some((true, e))),
        },
        Tool::Draw => {
            let q = snap(p);
            let close = wip.with_untracked(|w| {
                w.len() >= 3 && (w[0].0 - q.0).hypot(w[0].1 - q.1) <= 12.0 * metres_per_px()
            });
            if close {
                let pts = wip.get_untracked();
                wip.set(Vec::new());
                tool.set(Tool::None);
                fc.floor.update(|fl| {
                    if let Some(fl) = fl.as_mut() {
                        let id = fl.next_room_id();
                        let n = fl.rooms.len() + 1;
                        let h = fl.height;
                        fl.rooms.push(FloorRoom::new(
                            &id,
                            &fill(&t().unnamed, &[("{n}", n.to_string())]),
                            pts,
                            h,
                        ));
                    }
                });
            } else {
                wip.update(|w| w.push(q));
            }
        }
        Tool::Scale | Tool::AlignLine => {
            let q = snap(p);
            wip.update(|w| {
                if w.len() >= 2 {
                    w.clear();
                }
                w.push(q);
            });
            if tool.get_untracked() == Tool::AlignLine && wip.with_untracked(|w| w.len() == 2) {
                let w = wip.get_untracked();
                let a = (w[1].1 - w[0].1).atan2(w[1].0 - w[0].0).to_degrees();
                // the nearest axis
                let turn = -(((a + 45.0).rem_euclid(90.0)) - 45.0);
                if let (Some(old), Some(src)) = (placement.get_untracked(), fc.plan.get_untracked())
                {
                    let hid = hidden.get_untracked().unwrap_or_default();
                    let new = Placement::fit_with(
                        &src.drawing,
                        &hid,
                        old.metres_per_unit,
                        old.rotation_deg + turn,
                        old.stretch.clone(),
                    );
                    let deg = new.rotation_deg;
                    replace_placement(new, None);
                    status.set(Some((
                        false,
                        fill(&t().aligned, &[("{deg}", format!("{deg:.2}"))]),
                    )));
                }
                wip.set(Vec::new());
                tool.set(Tool::None);
            }
        }
        Tool::Route => {
            let q = (((p.0 * 20.0).round()) / 20.0, ((p.1 * 20.0).round()) / 20.0);
            // a click on the last point ends the route
            let end = wip.with_untracked(|w| {
                w.len() >= 2
                    && w.last()
                        .is_some_and(|l| (l.0 - q.0).hypot(l.1 - q.1) <= 12.0 * metres_per_px())
            });
            if end {
                finish_route();
            } else {
                wip.update(|w| w.push(q));
            }
        }
        Tool::Point(kind) => {
            let facing = fc.floor.with_untracked(|f| {
                f.as_ref()
                    .and_then(|f| {
                        f.rooms
                            .iter()
                            .find(|r| floorplan::rooms::inside(&r.outline, p))
                    })
                    .map(|r| {
                        super::zonal_emergency::facing_from_walls(&r.outline, p.0, p.1)
                            .rem_euclid(360.0)
                    })
            });
            update_em(&move |e| {
                e.points.push(EmphasisPoint {
                    kind,
                    x: p.0,
                    y: p.1,
                    z: None,
                    facing,
                })
            });
            tool.set(Tool::None);
        }
        Tool::None => {
            let hit = fc.floor.with_untracked(|f| {
                f.as_ref().and_then(|f| {
                    f.rooms
                        .iter()
                        .rev()
                        .find(|r| floorplan::rooms::inside(&r.outline, p))
                        .map(|r| r.id.clone())
                })
            });
            selected.set(hit);
        }
    };
    let on_down = move |ev: web_sys::PointerEvent| {
        if ev.button() != 0 {
            return;
        }
        if let Some(t) = ev
            .current_target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
        {
            let _ = t.set_pointer_capture(ev.pointer_id());
        }
        drag.set_value(Some((
            ev.client_x() as f64,
            ev.client_y() as f64,
            view_box.get_untracked(),
            false,
        )));
    };
    let on_move = move |ev: web_sys::PointerEvent| {
        let Some((x, y, vb, moved)) = drag.get_value() else {
            return;
        };
        let (dx, dy) = (ev.client_x() as f64 - x, ev.client_y() as f64 - y);
        if !moved && dx.hypot(dy) < 4.0 {
            return;
        }
        let k = metres_per_px();
        view_box.set((vb.0 - dx * k, vb.1 - dy * k, vb.2, vb.3));
        drag.set_value(Some((x, y, vb, true)));
    };
    let on_up = move |ev: web_sys::PointerEvent| {
        let Some((_, _, _, moved)) = drag.get_value() else {
            return;
        };
        drag.set_value(None);
        if !moved {
            if let Some(p) = to_floor(ev.client_x() as f64, ev.client_y() as f64) {
                click_at(p);
            }
        }
    };
    let on_wheel = move |ev: web_sys::WheelEvent| {
        ev.prevent_default();
        let Some(p) = to_floor(ev.client_x() as f64, ev.client_y() as f64) else {
            return;
        };
        let f = if ev.delta_y() > 0.0 { 1.15 } else { 1.0 / 1.15 };
        let (vx, vy, vw, vh) = view_box.get_untracked();
        view_box.set((p.0 - (p.0 - vx) * f, p.1 - (p.1 - vy) * f, vw * f, vh * f));
    };

    // the plan as SVG
    let plan_svg = move || {
        let (vx, vy, vw, vh) = view_box.get();
        let fs = vw / 90.0;
        let mut s = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{vx} {vy} {vw} {vh}\" style=\"width: 100%; height: 100%; display: block;\"><rect x=\"{vx}\" y=\"{vy}\" width=\"{vw}\" height=\"{vh}\" fill=\"#f6f7f9\"/>"
        );
        s.push_str(&underlay.get());
        let sel = selected.get();
        let res = results.get();
        fc.floor.with(|f| {
            for r in f.iter().flat_map(|f| f.rooms.iter()) {
                let sum = res.iter().find(|x| x.0 == r.id);
                let pts: Vec<String> = r.outline.iter().map(|p| format!("{:.3},{:.3}", p.0, p.1)).collect();
                let stroke = if sel.as_deref() == Some(r.id.as_str()) { "#1f6feb" } else { "#3d4450" };
                let w = if sel.as_deref() == Some(r.id.as_str()) { 2.5 } else { 1.0 };
                s.push_str(&format!(
                    "<polygon class=\"floor-room\" data-room=\"{}\" points=\"{}\" fill=\"{}\" stroke=\"{stroke}\" stroke-width=\"{w}\" vector-effect=\"non-scaling-stroke\"/>",
                    r.id,
                    pts.join(" "),
                    status_fill(sum.map(|x| &x.1))
                ));
                // what stands in it, as recognised on the plan
                for fx in &r.fixtures {
                    let pts: Vec<String> = fx.outline.iter().map(|p| format!("{:.3},{:.3}", p.0, p.1)).collect();
                    let n = fx.outline.len().max(1) as f64;
                    let (cx, cy) = fx.outline.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0 / n, a.1 + p.1 / n));
                    s.push_str(&format!(
                        "<g class=\"floor-fixture\" data-kind=\"{}\"><title>{}</title><polygon points=\"{}\" fill=\"rgba(47,111,159,0.10)\" stroke=\"#2f6f9f\" stroke-width=\"1\" stroke-dasharray=\"3 2\" vector-effect=\"non-scaling-stroke\"/><text x=\"{cx:.3}\" y=\"{cy:.3}\" font-size=\"{:.3}\" text-anchor=\"middle\" dominant-baseline=\"middle\">{}</text></g>",
                        fx.kind,
                        fixture_name(&t(), &fx.kind),
                        pts.join(" "),
                        fs * 0.9,
                        fixture_icon(&fx.kind)
                    ));
                }
                if let Some((_, _, pos)) = sum.filter(|_| !em_view.get()) {
                    for (x, y) in pos {
                        s.push_str(&format!("<circle cx=\"{x:.3}\" cy=\"{y:.3}\" r=\"{:.3}\" fill=\"#f2b632\" stroke=\"#6b4e00\" stroke-width=\"0.6\" vector-effect=\"non-scaling-stroke\"/>", fs * 0.28));
                    }
                }
                let (cx, cy) = r.outline.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0, a.1 + p.1));
                let n = r.outline.len().max(1) as f64;
                let name = r.name.replace('&', "&amp;").replace('<', "&lt;");
                s.push_str(&format!(
                    "<text x=\"{:.3}\" y=\"{:.3}\" font-size=\"{fs:.3}\" text-anchor=\"middle\" fill=\"#1d2430\" style=\"paint-order: stroke; stroke: rgba(255,255,255,0.8); stroke-width: {:.3};\">{name}</text>",
                    cx / n,
                    cy / n,
                    fs * 0.25
                ));
            }
        });
        // emergency lighting: the floor's colours, the routes (green where
        // they pass), the doors, the luminaires, the points
        let em_out = em.get().0;
        if let (Some(g), Some(out)) = (em_grid.get(), em_out.as_ref()) {
            let bands = super::zonal_emergency::floor_bands(&out.limits);
            s.push_str(&format!(
                "<g opacity=\"0.85\">{}</g>",
                super::zonal_emergency::floor_svg(&g, &bands, 0.0, 0.0, 1.0)
            ));
        }
        fc.floor.with(|f| {
            let Some(e) = f.as_ref().and_then(|f| f.emergency.as_ref()) else { return };
            for (i, r) in e.routes.iter().enumerate() {
                let pass = em_out.as_ref().and_then(|o| o.report.routes.get(i)).map(|x| x.pass());
                let colour = match pass {
                    Some(false) => "#d1242f",
                    _ => "#00924a",
                };
                let pts: Vec<String> = r.path.iter().map(|p| format!("{:.3},{:.3}", p.0, p.1)).collect();
                s.push_str(&format!(
                    "<polyline class=\"floor-route\" data-route=\"{i}\" data-pass=\"{}\" points=\"{}\" fill=\"none\" stroke=\"{colour}\" stroke-opacity=\"0.35\" stroke-width=\"{:.3}\" stroke-linejoin=\"round\"/>",
                    pass.map(|p| p.to_string()).unwrap_or_default(),
                    pts.join(" "),
                    r.width
                ));
                s.push_str(&format!("<polyline points=\"{}\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"1.5\" stroke-dasharray=\"6 4\" vector-effect=\"non-scaling-stroke\"/>", pts.join(" ")));
            }
            for p in &e.points {
                s.push_str(&format!(
                    "<text class=\"floor-em-point\" x=\"{:.3}\" y=\"{:.3}\" font-size=\"{:.3}\" text-anchor=\"middle\" dominant-baseline=\"middle\">{}</text>",
                    p.x,
                    p.y,
                    fs * 1.2,
                    super::zonal_emergency::kind_icon(p.kind)
                ));
            }
        });
        if let Some(out) = em_out.as_ref() {
            for d in &out.doors {
                let (hx, hy) = (d.along.0 * d.width / 2.0, d.along.1 * d.width / 2.0);
                s.push_str(&format!("<line class=\"floor-door\" x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"#d97706\" stroke-width=\"3\" vector-effect=\"non-scaling-stroke\"/>", d.centre.0 - hx, d.centre.1 - hy, d.centre.0 + hx, d.centre.1 + hy));
            }
            let h = fs * 0.32;
            for (x, y, _) in &out.positions {
                s.push_str(&format!(
                    "<g class=\"floor-em-lum\"><rect x=\"{:.3}\" y=\"{:.3}\" width=\"{:.3}\" height=\"{:.3}\" fill=\"#ffffff\" stroke=\"#00924a\" stroke-width=\"1.5\" vector-effect=\"non-scaling-stroke\"/><text x=\"{x:.3}\" y=\"{y:.3}\" font-size=\"{:.3}\" text-anchor=\"middle\" dominant-baseline=\"central\" fill=\"#00924a\" font-weight=\"700\">E</text></g>",
                    x - h,
                    y - h,
                    2.0 * h,
                    2.0 * h,
                    h * 1.4
                ));
            }
        }
        let w = wip.get();
        if !w.is_empty() {
            let pts: Vec<String> = w.iter().map(|p| format!("{:.3},{:.3}", p.0, p.1)).collect();
            s.push_str(&format!("<polyline points=\"{}\" fill=\"none\" stroke=\"#d1242f\" stroke-width=\"2\" vector-effect=\"non-scaling-stroke\"/>", pts.join(" ")));
            for p in &w {
                s.push_str(&format!(
                    "<circle cx=\"{:.3}\" cy=\"{:.3}\" r=\"{:.3}\" fill=\"#d1242f\"/>",
                    p.0,
                    p.1,
                    fs * 0.2
                ));
            }
        }
        s.push_str("</svg>");
        s
    };

    // ── the scale ─────────────────────────────────────────────────────
    let scale_text = move || {
        let tx = t();
        let Some(r) = plan_ref_of() else {
            return String::new();
        };
        let from = r.scale_from.clone();
        if let Some(u) = from.strip_prefix("units:") {
            fill(&tx.scale_units, &[("{unit}", u.into())])
        } else if let Some(n) = from.strip_prefix("note:") {
            fill(&tx.scale_note, &[("{n}", n.into())])
        } else if let Some(u) = from.strip_prefix("assumed:") {
            fill(&tx.scale_assumed, &[("{unit}", u.into())])
        } else if from == "points" {
            tx.scale_set
        } else if let Some(n) = from.strip_prefix("dims:") {
            let list = plan_dims.get().map(|d| dims_list(&d)).unwrap_or_default();
            fill(&tx.scale_dims, &[("{n}", n.into()), ("{list}", list)])
        } else if let Some(n) = from.strip_prefix("dims-stretch:") {
            let list = plan_dims.get().map(|d| dims_list(&d)).unwrap_or_default();
            let (x, y) = r
                .stretch
                .as_ref()
                .map(|s| (s.x_scale, s.y_scale))
                .unwrap_or((r.metres_per_unit, r.metres_per_unit));
            fill(
                &tx.scale_stretch,
                &[
                    ("{n}", n.into()),
                    ("{list}", list),
                    ("{x}", format!("{:.2}", x * 100.0)),
                    ("{y}", format!("{:.2}", y * 100.0)),
                ],
            )
        } else {
            tx.scale_unknown
        }
    };
    let apply_scale = move |_| {
        let w = wip.get_untracked();
        let Ok(metres) = distance
            .get_untracked()
            .trim()
            .replace(',', ".")
            .parse::<f64>()
        else {
            return;
        };
        if w.len() != 2 || metres <= 0.0 {
            return;
        }
        let (Some(old), Some(src)) = (placement.get_untracked(), fc.plan.get_untracked()) else {
            return;
        };
        // the two points in drawing units (a stretch gives way to one scale)
        let (a, b) = (old.invert(w[0]), old.invert(w[1]));
        let units = (b.0 - a.0).hypot(b.1 - a.1);
        if units <= 0.0 {
            return;
        }
        let hid = hidden.get_untracked().unwrap_or_default();
        let new = Placement::fit(&src.drawing, &hid, metres / units, old.rotation_deg);
        replace_placement(new, Some("points".into()));
        wip.set(Vec::new());
        tool.set(Tool::None);
        distance.set(String::new());
        fit_view();
    };
    let align_walls = move |_| {
        let (Some(old), Some(src)) = (placement.get_untracked(), fc.plan.get_untracked()) else {
            return;
        };
        let hid = hidden.get_untracked().unwrap_or_default();
        let Some(a) = src.drawing.dominant_angle(&hid) else {
            return;
        };
        let new = Placement::fit_with(&src.drawing, &hid, old.metres_per_unit, -a, old.stretch);
        replace_placement(new, None);
        status.set(Some((
            false,
            fill(&t().aligned, &[("{deg}", format!("{:.2}", -a))]),
        )));
        fit_view();
    };

    // ── the floor report ──────────────────────────────────────────────
    let make_pdf = move |_| {
        let Some(f) = fc.floor.get_untracked() else {
            return;
        };
        let tx = t();
        let em_out = em.get_untracked().0;
        let res = results.get_untracked();
        let tot = totals.get_untracked();
        let esc = |s: &str| {
            s.replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('#', "\\#")
                .replace('$', "\\$")
                .replace('*', "\\*")
                .replace('_', "\\_")
                .replace('@', "\\@")
                .replace('<', "\\<")
        };
        let svg = {
            let (x0, y0, x1, y1) = f
                .rooms
                .iter()
                .flat_map(|r| r.outline.iter())
                .fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |b, p| {
                    (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1))
                });
            let (w, h) = ((x1 - x0).max(1.0) + 2.0, (y1 - y0).max(1.0) + 2.0);
            let mut s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {w} {h}\" width=\"{}\" height=\"{}\">", x0 - 1.0, y0 - 1.0, w * 20.0, h * 20.0);
            if let (Some(pl), Some(hid)) = (placement.get_untracked(), hidden.get_untracked()) {
                if let Some(p) = fc.plan.get_untracked() {
                    s.push_str(&format!(
                        "<g opacity=\"0.45\">{}</g>",
                        floorplan::underlay_svg(&p.drawing, &pl, &hid, "#666")
                            .replace(" vector-effect=\"non-scaling-stroke\"", "")
                            .replace("stroke-width=\"1.2\"", "stroke-width=\"0.04\"")
                            .replace("stroke-width=\"0.8\"", "stroke-width=\"0.02\"")
                    ));
                }
            }
            for r in &f.rooms {
                let sum = res.iter().find(|x| x.0 == r.id);
                let pts: Vec<String> = r
                    .outline
                    .iter()
                    .map(|p| format!("{:.3},{:.3}", p.0, p.1))
                    .collect();
                s.push_str(&format!(
                    "<polygon points=\"{}\" fill=\"{}\" stroke=\"#333\" stroke-width=\"0.05\"/>",
                    pts.join(" "),
                    status_fill(sum.map(|x| &x.1))
                ));
                if let Some((_, _, pos)) = sum {
                    for (x, y) in pos {
                        s.push_str(&format!("<circle cx=\"{x:.3}\" cy=\"{y:.3}\" r=\"0.15\" fill=\"#f2b632\" stroke=\"#6b4e00\" stroke-width=\"0.03\"/>"));
                    }
                }
                let (cx, cy) = r
                    .outline
                    .iter()
                    .fold((0.0, 0.0), |a, p| (a.0 + p.0, a.1 + p.1));
                let n = r.outline.len().max(1) as f64;
                s.push_str(&format!("<text x=\"{:.3}\" y=\"{:.3}\" font-size=\"0.45\" text-anchor=\"middle\" font-family=\"sans-serif\">{}</text>", cx / n, cy / n, r.name.replace('&', "&amp;").replace('<', "&lt;")));
            }
            // escape routes, doors, emergency luminaires
            if let (Some(e), Some(out)) = (f.emergency.as_ref(), em_out.as_ref()) {
                for (i, r) in e.routes.iter().enumerate() {
                    let ok = out.report.routes.get(i).is_none_or(|x| x.pass());
                    let pts: Vec<String> = r
                        .path
                        .iter()
                        .map(|p| format!("{:.3},{:.3}", p.0, p.1))
                        .collect();
                    s.push_str(&format!("<polyline points=\"{}\" fill=\"none\" stroke=\"{}\" stroke-opacity=\"0.35\" stroke-width=\"{:.3}\" stroke-linejoin=\"round\"/>", pts.join(" "), if ok { "#00924a" } else { "#d1242f" }, r.width));
                }
                for d in &out.doors {
                    let (hx, hy) = (d.along.0 * d.width / 2.0, d.along.1 * d.width / 2.0);
                    s.push_str(&format!("<line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"#d97706\" stroke-width=\"0.12\"/>", d.centre.0 - hx, d.centre.1 - hy, d.centre.0 + hx, d.centre.1 + hy));
                }
                for (x, y, _) in &out.positions {
                    s.push_str(&format!("<rect x=\"{:.3}\" y=\"{:.3}\" width=\"0.4\" height=\"0.4\" fill=\"#fff\" stroke=\"#00924a\" stroke-width=\"0.05\"/><text x=\"{x:.3}\" y=\"{:.3}\" font-size=\"0.3\" text-anchor=\"middle\" font-family=\"sans-serif\" fill=\"#00924a\">E</text>", x - 0.2, y - 0.2, y + 0.1));
                }
            }
            s.push_str("</svg>");
            s
        };
        let mut typ = String::new();
        typ.push_str(
            "#set page(paper: \"a4\", flipped: true, margin: 1.5cm)\n#set text(size: 9pt)\n",
        );
        typ.push_str(&format!(
            "= {}\n\n",
            esc(&fill(&tx.report_title, &[("{name}", f.name.clone())]))
        ));
        typ.push_str(&format!(
            "{}\n\n",
            esc(&fill(
                &tx.report_totals,
                &[
                    ("{rooms}", tot.rooms.to_string()),
                    ("{area}", format!("{:.1}", tot.area)),
                    ("{count}", tot.count.to_string()),
                    ("{watts}", format!("{:.0}", tot.watts)),
                    ("{lpd}", format!("{:.2}", tot.lpd())),
                ]
            ))
        ));
        typ.push_str(&format!(
            "#align(center)[#image(bytes(\"{}\"), width: 100%)]\n\n",
            svg.replace('\\', "\\\\").replace('"', "\\\"")
        ));
        typ.push_str(&format!("== {}\n\n", esc(&tx.report_rooms)));
        typ.push_str("#table(columns: 9, align: (left, left, right, right, left, right, right, right, right),\n");
        for h in [
            &tx.col_room,
            &tx.col_type,
            &tx.col_area,
            &tx.col_height,
            &tx.col_luminaire,
            &tx.col_count,
            &tx.col_em,
            &tx.col_u0,
            &tx.col_lpd,
        ] {
            typ.push_str(&format!("[*{}*], ", esc(h)));
        }
        typ.push('\n');
        for r in &f.rooms {
            let p = r.params();
            let lum = r
                .luminaire
                .as_ref()
                .and_then(|id| projects.and_then(|pc| pc.item(id)).map(|i| i.name))
                .unwrap_or_else(|| tx.loaded_luminaire.clone());
            let (count, em, u0, lpd) = res
                .iter()
                .find(|x| x.0 == r.id)
                .map(|x| {
                    (
                        x.1.count.to_string(),
                        format!("{:.0} / {:.0}", x.1.achieved, x.1.target),
                        x.1.uniformity
                            .map(|u| format!("{u:.2}"))
                            .unwrap_or_default(),
                        format!("{:.2}", x.1.lpd()),
                    )
                })
                .unwrap_or_default();
            typ.push_str(&format!(
                "[{}], [{}], [{:.1}], [{:.2}], [{}], [{}], [{}], [{}], [{}],\n",
                esc(&r.name),
                esc(p.preset.label()),
                r.area(),
                p.height,
                esc(&lum),
                count,
                em,
                u0,
                lpd
            ));
        }
        typ.push_str(")\n");
        // the escape routes, checked over the floor
        if let Some(out) = em_out.as_ref() {
            let e = em_t();
            typ.push_str(&format!(
                "\n== {} · {}\n\n",
                esc(tx.em_title.trim_start_matches("🚨").trim()),
                esc(&out.limits.name)
            ));
            let failed = out
                .report
                .checks
                .iter()
                .filter(|c| c.pass == Some(false))
                .count();
            typ.push_str(&format!(
                "{} · {}\n\n",
                esc(&fill(
                    &tx.em_summary,
                    &[
                        ("{n}", out.positions.len().to_string()),
                        ("{doors}", out.doors.len().to_string())
                    ]
                )),
                esc(&if failed == 0 {
                    tx.em_all_pass.clone()
                } else {
                    fill(&tx.em_not_met, &[("{n}", failed.to_string())])
                })
            ));
            typ.push_str("#table(columns: 4, align: (left, right, right, center),\n");
            typ.push_str(&format!(
                "[*{}*], [*{}*], [*{}*], [],\n",
                esc(&e.col_what),
                esc(&e.col_value),
                esc(&e.col_required)
            ));
            for c in &out.report.checks {
                let (mut what, value, req, pass) =
                    super::zonal_emergency::check_row(&e, &out.report, &out.limits, c);
                if let eulumdat::emergency::Subject::Area(i) = c.subject {
                    if let Some(a) = out.report.open_areas.get(i) {
                        what = format!("{} · {what}", a.name);
                    }
                }
                typ.push_str(&format!(
                    "[{}], [{}], [{}], [{}],\n",
                    esc(&what),
                    esc(&value),
                    esc(&req),
                    match pass {
                        Some(true) => "✓",
                        Some(false) => "✗",
                        None => "",
                    }
                ));
            }
            typ.push_str(")\n");
        }
        let file = format!(
            "floor_{}.pdf",
            f.name.replace(|c: char| !c.is_alphanumeric(), "_")
        );
        pdf_busy.set(true);
        leptos::task::spawn_local(async move {
            match super::app::compile_typst_to_pdf(&typ).await {
                Ok(pdf) => super::file_handler::download_bytes(&file, &pdf, "application/pdf"),
                Err(_) => super::file_handler::download_file(
                    &file.replace(".pdf", ".typ"),
                    &typ,
                    "text/plain",
                ),
            }
            pdf_busy.set(false);
        });
    };

    // ── the floor in 3D ───────────────────────────────────────────────
    let build_model = move || -> Option<eulumdat::zonal::floor3d::FloorModel> {
        let f = fc.floor.get_untracked()?;
        let res = results.get_untracked();
        let normal: Vec<eulumdat::zonal::floor3d::RoomFixtures> = f
            .rooms
            .iter()
            .enumerate()
            .filter_map(|(k, r)| {
                let (_, _, pos) = res.iter().find(|x| x.0 == r.id)?;
                let p = r.params();
                Some((k, pos.clone(), p.height - p.suspension))
            })
            .collect();
        let out = em.get_untracked().0;
        let emergency = out
            .as_ref()
            .map(|o| o.positions.clone())
            .unwrap_or_default();
        let em_h = out.as_ref().map_or(f.height, |o| o.height);
        Some(eulumdat::zonal::floor3d::FloorModel::build(
            &f, f.height, &normal, &emergency, em_h,
        ))
    };
    let file_base = move || {
        fc.floor
            .with_untracked(|f| f.as_ref().map(|f| f.name.clone()))
            .unwrap_or_default()
            .chars()
            .map(|c| {
                if c.is_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .collect::<String>()
    };
    // the rooms' luminaires as a list of types: (key, name, LDT text) and
    // each room's index into it (None = the loaded luminaire)
    let luminaire_types = move || -> (Vec<(String, String)>, Vec<Option<usize>>) {
        let rooms = fc
            .floor
            .with_untracked(|f| f.as_ref().map(|f| f.rooms.clone()).unwrap_or_default());
        let mut types: Vec<(String, String, String)> = Vec::new();
        let mut index = Vec::new();
        for r in &rooms {
            let key = r.luminaire.clone().unwrap_or_default();
            let i = match types.iter().position(|t| t.0 == key) {
                Some(i) => i,
                None => {
                    let lum = luminaire(&r.luminaire);
                    let name = if lum.0.luminaire_name.trim().is_empty() {
                        t().loaded_luminaire
                    } else {
                        lum.0.luminaire_name.clone()
                    };
                    types.push((key, name, lum.0.to_ldt()));
                    types.len() - 1
                }
            };
            index.push(Some(i));
        }
        (types.into_iter().map(|t| (t.1, t.2)).collect(), index)
    };
    let open_scene = move |_| {
        use eulumdat_scene::glam::Vec2;
        use eulumdat_scene::scene::{
            plan_from_floor, EmStandard, PlanEmergency, PlanPhotometry, PlanPoint,
        };
        let Some(model) = build_model() else { return };
        let Some(open) = open_light_scene else {
            return;
        };
        let (types, index) = luminaire_types();
        // type 0 is the scene's own luminaire (the loaded one): the room
        // luminaires go in as types 1, 2, …
        let mut photometries: Vec<PlanPhotometry> = types
            .iter()
            .map(|(name, ldt)| PlanPhotometry {
                name: name.clone(),
                ldt: ldt.clone(),
            })
            .collect();
        let room_photometry: Vec<u8> = index
            .iter()
            .map(|i| i.map_or(0, |i| (i + 1) as u8))
            .collect();
        let f = fc.floor.get_untracked();
        let out = em.get_untracked().0;
        let mut emergency_type = 0u8;
        let emergency = match (f.as_ref().and_then(|f| f.emergency.clone()), out.as_ref()) {
            (Some(e), Some(o)) => {
                let ldt = eulumdat::emergency::at_flux(&o.ldt, o.mf * o.flux);
                photometries.push(PlanPhotometry {
                    name: format!(
                        "{} (emergency, {:.0} lm × MF {:.2})",
                        o.ldt.luminaire_name, o.flux, o.mf
                    ),
                    ldt: ldt.to_ldt(),
                });
                emergency_type = photometries.len() as u8;
                Some(PlanEmergency {
                    routes: e
                        .routes
                        .iter()
                        .map(|r| {
                            (
                                r.path
                                    .iter()
                                    .map(|p| Vec2::new(p.0 as f32, p.1 as f32))
                                    .collect(),
                                r.width as f32,
                            )
                        })
                        .collect(),
                    route_stairs: e
                        .routes
                        .iter()
                        .map(|r| r.place == PlaceCategory::StairsOrRefuge)
                        .collect(),
                    standard: EmStandard::from_limits(
                        &o.limits,
                        PlaceCategory::CrowdedPlace,
                        super::zonal_emergency::floor_bands(&o.limits)[5] as f32,
                    ),
                    open_area: None,
                    points: e
                        .points
                        .iter()
                        .map(|p| PlanPoint {
                            position: Vec2::new(p.x as f32, p.y as f32),
                            height: p.z.unwrap_or(1.2) as f32,
                            facing_deg: p.facing.unwrap_or(90.0) as f32,
                            symbol: super::zonal_emergency::kind_icon(p.kind).to_string(),
                            vertical: p.kind.needs_vertical_illuminance(),
                        })
                        .collect(),
                })
            }
            _ => None,
        };
        let name = f.as_ref().map(|f| f.name.clone()).unwrap_or_default();
        let plan = plan_from_floor(
            &model,
            name,
            photometries,
            &room_photometry,
            emergency_type,
            emergency,
        );
        open.0.run(plan);
    };
    let download_glb = move |_| {
        if let Some(m) = build_model() {
            super::file_handler::download_bytes(
                &format!("{}.glb", file_base()),
                &m.to_glb(),
                "model/gltf-binary",
            );
        }
    };
    let download_obj = move |_| {
        if let Some(m) = build_model() {
            let base = file_base();
            let mtl_name = format!("{base}.mtl");
            let (obj, mtl) = m.to_obj(&mtl_name);
            let zip = zip_stored(&[
                (&format!("{base}.obj"), obj.as_bytes()),
                (&mtl_name, mtl.as_bytes()),
            ]);
            super::file_handler::download_bytes(
                &format!("{base}_obj.zip"),
                &zip,
                "application/zip",
            );
        }
    };
    #[cfg(feature = "ifc-export")]
    let download_ifc = move |_| {
        use eulumdat_ifc::export::{floor_to_ifc, ExportOptions, ExportPhotometry};
        let Some(m) = build_model() else { return };
        let (types, index) = luminaire_types();
        let mut ph: Vec<ExportPhotometry> = types
            .into_iter()
            .map(|(name, ldt)| ExportPhotometry { name, ldt })
            .collect();
        let em_index = em.get_untracked().0.map(|o| {
            ph.push(ExportPhotometry {
                name: format!("{} (emergency)", o.ldt.luminaire_name),
                ldt: eulumdat::emergency::at_flux(&o.ldt, o.flux).to_ldt(),
            });
            ph.len() - 1
        });
        let name = fc
            .floor
            .with_untracked(|f| f.as_ref().map(|f| f.name.clone()))
            .unwrap_or_default();
        let ifc = floor_to_ifc(
            &m,
            &name,
            &index,
            em_index,
            &ph,
            &ExportOptions {
                project: name.clone(),
                ..ExportOptions::default()
            },
        );
        super::file_handler::download_file(
            &format!("{}.ifc", file_base()),
            &ifc,
            "application/x-step",
        );
    };
    #[cfg(not(feature = "ifc-export"))]
    let download_ifc = move |_: leptos::ev::MouseEvent| {};
    let has_ifc = cfg!(feature = "ifc-export");

    let design = move |id: String| {
        let Some(r) = fc.floor.with_untracked(|f| {
            f.as_ref()
                .and_then(|f| f.rooms.iter().find(|r| r.id == id).cloned())
        }) else {
            return;
        };
        // the designer reads its link when it starts
        super::zonal_designer::set_hash(&format!("#interior?{}", r.design));
        if let (Some(item), Some(p), Some(open)) =
            (r.luminaire.clone(), projects, open_project_item)
        {
            open.0.run((p.current_id.get_untracked(), item));
        }
        fc.editing.set(Some(id));
    };

    let luminaire_options = move || {
        let mut v = vec![(String::new(), t().loaded_luminaire)];
        if let Some(p) = projects {
            v.extend(p.luminaire_items());
        }
        v
    };
    let floors = move || projects.map(|p| p.floors()).unwrap_or_default();

    view! {
        <div class="floor-view" style="display: flex; flex-direction: column; gap: 10px;">
            <p class="zonal-sensors-hint" style="margin: 0;">{move || t().intro}</p>
            // floor: choose, new, name, open a plan
            <div class="floor-bar" style="display: flex; gap: 8px; flex-wrap: wrap; align-items: center;">
                <label style="font-size: 0.85rem;">{move || t().floor_label}" "
                    <select class="floor-select" on:change=move |ev| {
                        let id = event_target_value(&ev);
                        if let Some((_, _, json)) = floors().into_iter().find(|f| f.0 == id) {
                            if let Ok(f) = serde_json::from_str::<FloorDesign>(&json) {
                                fc.plan.set(None);
                                fc.chosen.set_value(true);
                                fc.floor.set(Some(f));
                                finder_cache.set_value(None);
                                lum_cache.update_value(|c| c.clear());
                                load_plan_of_floor();
                            }
                        }
                    }>
                        {move || {
                            let cur = fc.floor.with(|f| f.as_ref().map(|f| format!("floor-{}", f.id)));
                            let mut list = floors();
                            if let (Some(c), Some(f)) = (cur.clone(), fc.floor.get()) {
                                if !list.iter().any(|x| x.0 == c) {
                                    list.insert(0, (c, f.name.clone(), String::new()));
                                }
                            }
                            list.into_iter().map(|(id, name, _)| {
                                let sel = cur.as_deref() == Some(id.as_str());
                                view! { <option value=id selected=sel>{name}</option> }
                            }).collect_view()
                        }}
                    </select>
                </label>
                <input class="floor-name" type="text" style="width: 12em;"
                    prop:value=move || fc.floor.with(|f| f.as_ref().map(|f| f.name.clone()).unwrap_or_default())
                    on:change=move |ev| {
                        let v = event_target_value(&ev);
                        fc.floor.update(|f| if let Some(f) = f.as_mut() { f.name = v; });
                    } />
                <button class="btn btn-secondary floor-new" on:click=move |_| {
                    let n = floors().len() + 1;
                    fc.plan.set(None);
                    finder_cache.set_value(None);
                    fc.chosen.set_value(true);
                    fc.floor.set(Some(FloorDesign::new(&format!("{:x}", now() as u64), &fill(&t().default_name, &[("{n}", n.to_string())]))));
                    status.set(None);
                }>{move || t().new_floor}</button>
                <label class="btn btn-primary floor-open" style="cursor: pointer;">
                    {move || t().open_plan}
                    <input class="floor-file" type="file" accept=".dxf,.pdf,.svg,.png,.jpg,.jpeg,.webp,.ifc,.ifcx,.dwg" style="display: none;" on:change=on_file />
                </label>
            </div>
            // an IFC model: its storeys
            {move || building.get().map(|b| {
                let opts: Vec<(usize, String, usize)> = (0..b.storeys.len()).map(|s| (s, b.storeys[s].name.clone(), b.storey_plans(Some(s)).len())).filter(|x| x.2 > 0).collect();
                let n_now = move || building.with(|b| b.as_ref().map(|b| b.storey_plans(storey.get()).len()).unwrap_or(0));
                view! {
                    <div class="floor-ifc" style="display: flex; gap: 8px; align-items: center; flex-wrap: wrap;">
                        <label style="font-size: 0.85rem;">{move || t().storey}" "
                            <select class="floor-ifc-storey" on:change=move |ev| storey.set(event_target_value(&ev).parse().ok())>
                                {opts.into_iter().map(|(s, name, n)| view! { <option value=s.to_string() selected=move || storey.get() == Some(s)>{format!("{name} ({n})")}</option> }).collect_view()}
                            </select>
                        </label>
                        <button class="btn btn-primary floor-ifc-take" on:click=take_storey>{move || fill(&t().take_storey, &[("{n}", n_now().to_string())])}</button>
                    </div>
                }
            })}
            {move || status.get().map(|(err, s)| view! {
                <p class=if err { "floor-status floor-status-error" } else { "floor-status" }
                    style=if err { "margin: 0; color: var(--error, #d1242f); font-size: 0.85rem;" } else { "margin: 0; color: #16a34a; font-size: 0.85rem;" }>{s}</p>
            })}
            // the plan's tools
            {move || plan_ref_of().filter(|r| r.kind != "ifc").map(|_| {
                view! {
                    <div class="floor-tools" style="display: flex; gap: 8px; flex-wrap: wrap; align-items: center; font-size: 0.85rem;">
                        <span class="floor-scale" data-from=move || plan_ref_of().map(|r| r.scale_from).unwrap_or_default()>
                            <strong>{move || t().scale}": "</strong>{scale_text}
                        </span>
                        <button class="btn btn-secondary floor-set-scale" on:click=move |_| { wip.set(Vec::new()); tool.set(Tool::Scale); status.set(Some((false, t().set_scale_hint))); }>{move || t().set_scale}</button>
                        <button class="btn btn-secondary floor-align" on:click=align_walls>{move || t().align}</button>
                        {move || fc.plan.with(|p| p.as_ref().is_some_and(|p| p.drawing.ink.is_some())).then(|| view! {
                            <button class="btn btn-secondary floor-read" title=move || t().rd_title
                                disabled=move || reading_texts.get()
                                on:click=move |_| read_texts(false)>{move || t().rd_read}</button>
                        })}
                        <label>{move || t().opacity}" "
                            <input type="range" min="0.1" max="1" step="0.05" style="width: 6em; vertical-align: middle;"
                                prop:value=move || plan_ref_of().map(|r| r.opacity).unwrap_or(0.6).to_string()
                                on:input=move |ev| { let v: f64 = event_target_value(&ev).parse().unwrap_or(0.6); update_plan_ref(&move |r| r.opacity = v); } />
                        </label>
                        <label>{move || t().close_gaps}" "
                            <input class="floor-gaps" type="number" min="0" max="6" step="0.1" style="width: 4.5em;"
                                prop:value=move || plan_ref_of().map(|r| r.close_gaps).unwrap_or(2.5).to_string()
                                on:change=move |ev| { let v: f64 = event_target_value(&ev).parse().unwrap_or(2.5); update_plan_ref(&move |r| r.close_gaps = v.clamp(0.0, 6.0)); } />
                        </label>
                    </div>
                    {move || (tool.get() == Tool::Scale && wip.with(|w| w.len() == 2)).then(|| view! {
                        <div class="floor-scale-input" style="display: flex; gap: 6px; align-items: center; font-size: 0.85rem;">
                            <label>{move || t().distance_m}" "
                                <input class="floor-distance" type="text" style="width: 6em;" prop:value=move || distance.get() on:input=move |ev| distance.set(event_target_value(&ev)) /></label>
                            <button class="btn btn-primary floor-scale-apply" on:click=apply_scale>{move || t().apply}</button>
                            <button class="btn btn-secondary" on:click=move |_| { wip.set(Vec::new()); tool.set(Tool::None); }>{move || t().cancel}</button>
                        </div>
                    })}
                    <details class="floor-layers">
                        <summary style="font-size: 0.85rem; cursor: pointer;">{move || {
                            let (shown, n) = hidden.get().map(|h| (h.iter().filter(|x| !**x).count(), h.len())).unwrap_or((0, 0));
                            fill(&t().layers, &[("{shown}", shown.to_string()), ("{n}", n.to_string())])
                        }}</summary>
                        <div style="display: flex; flex-wrap: wrap; gap: 4px 14px; font-size: 0.82rem; padding: 4px 0;">
                            {move || fc.plan.get().map(|p| {
                                let hid = hidden.get().unwrap_or_default();
                                p.drawing.layers.iter().enumerate().map(|(i, l)| {
                                    let name = l.name.clone();
                                    let attr = l.name.clone();
                                    let default = l.hidden;
                                    let shown = !hid.get(i).copied().unwrap_or(false);
                                    view! {
                                        <label class="floor-layer" data-layer=attr>
                                            <input type="checkbox" prop:checked=shown on:change=move |ev| {
                                                let show = event_target_checked(&ev);
                                                let n = name.clone();
                                                update_plan_ref(&move |r| {
                                                    r.hidden_layers.retain(|x| *x != n);
                                                    r.shown_layers.retain(|x| *x != n);
                                                    if show && default { r.shown_layers.push(n.clone()); }
                                                    if !show && !default { r.hidden_layers.push(n.clone()); }
                                                });
                                            } />
                                            {format!(" {} ({})", l.name, l.items)}
                                        </label>
                                    }
                                }).collect_view()
                            })}
                        </div>
                    </details>
                }
            })}
            // room tools
            <div class="floor-room-tools" style="display: flex; gap: 8px; flex-wrap: wrap; align-items: center;">
                <button class="btn btn-primary floor-find" disabled=move || fc.plan.with(|p| p.is_none()) on:click=find_all>{move || t().find_rooms}</button>
                <button class=move || format!("btn {} floor-pick", if tool.get() == Tool::Pick { "btn-primary" } else { "btn-secondary" })
                    disabled=move || fc.plan.with(|p| p.is_none())
                    on:click=move |_| { wip.set(Vec::new()); tool.set(if tool.get_untracked() == Tool::Pick { Tool::None } else { Tool::Pick }); status.set(Some((false, t().pick_hint))); }>{move || t().pick_room}</button>
                <button class=move || format!("btn {} floor-draw", if tool.get() == Tool::Draw { "btn-primary" } else { "btn-secondary" })
                    on:click=move |_| { wip.set(Vec::new()); tool.set(if tool.get_untracked() == Tool::Draw { Tool::None } else { Tool::Draw }); status.set(Some((false, t().draw_hint))); }>{move || t().draw_room}</button>
                <button class="btn btn-secondary floor-clear" disabled=move || fc.floor.with(|f| f.as_ref().is_none_or(|f| f.rooms.is_empty()))
                    on:click=move |_| {
                        if clear_armed.get_untracked() {
                            fc.floor.update(|f| if let Some(f) = f.as_mut() { f.rooms.clear(); });
                            clear_armed.set(false);
                        } else {
                            clear_armed.set(true);
                        }
                    }>{move || if clear_armed.get() { t().clear_confirm } else { t().clear_rooms }}</button>
                <button class="btn btn-secondary floor-pdf" disabled=move || pdf_busy.get() || fc.floor.with(|f| f.as_ref().is_none_or(|f| f.rooms.is_empty())) on:click=make_pdf>{move || t().pdf}</button>
            </div>
            // the plan
            <div class="floor-plan" node_ref=plan_ref
                style=move || format!("height: 62vh; min-height: 360px; border: 1px solid var(--border, #d0d7de); border-radius: 6px; overflow: hidden; touch-action: none; background: #f6f7f9; cursor: {};", if tool.get() == Tool::None { "grab" } else { "crosshair" })
                on:pointerdown=on_down on:pointermove=on_move on:pointerup=on_up on:wheel=on_wheel
                inner_html=plan_svg></div>
            <p style="margin: 0; font-size: 0.78rem; opacity: 0.7;">{move || t().zoom_hint}</p>
            // escape routes: the floor's emergency lighting
            <details class="floor-em" open=move || fc.floor.with(|f| f.as_ref().is_some_and(|f| f.emergency.is_some()))
                style="border: 1px solid var(--border, #d0d7de); border-radius: 6px; padding: 6px 10px;">
                <summary style="cursor: pointer; font-weight: 600;">{move || t().em_title}</summary>
                <p class="zonal-sensors-hint" style="margin: 4px 0;">{move || t().em_intro}</p>
                {move || {
                    let e = em_t();
                    let has = fc.floor.with(|f| f.as_ref().is_some_and(|f| f.emergency.is_some()));
                    if !has {
                        return view! {
                            <button class="btn btn-primary floor-em-start" on:click=move |_| update_em(&|_| {})>{t().em_start}</button>
                        }.into_any();
                    }
                    let cfg = fc.floor.with(|f| f.as_ref().and_then(|f| f.emergency.clone())).unwrap_or_else(|| FloorEmergency::new("en1838"));
                    let lims = Limits::by_id(&cfg.standard).unwrap_or_else(Limits::en1838);
                    let per_place = lims.places.is_some();
                    let std_id = cfg.standard.clone();
                    let lum_opts: Vec<(String, String)> = {
                        let mut v = vec![("route".to_string(), e.lum_demo_route.clone()), ("open".to_string(), e.lum_demo_open.clone()), ("loaded".to_string(), e.lum_loaded.clone())];
                        if let Some(p) = projects {
                            v.extend(p.luminaire_items());
                        }
                        v
                    };
                    let cur_lum = cfg.luminaire.clone();
                    let e2 = e.clone();
                    view! {
                        <div style="display: flex; gap: 10px; flex-wrap: wrap; align-items: center; font-size: 0.85rem; margin: 6px 0;">
                            <label>{e.standard.clone()}" "
                                <select class="floor-em-standard" on:change=move |ev| { let v = event_target_value(&ev); update_em(&move |c| c.standard = v.clone()); }>
                                    {[("europe", e.group_europe.clone()), ("americas", e.group_americas.clone()), ("asia", e.group_asia.clone())].into_iter().map(|(g, label)| {
                                        let e = e2.clone();
                                        let cur = std_id.clone();
                                        view! {
                                            <optgroup label=label>
                                                {Limits::all().into_iter().filter(|l| l.group() == g).map(|l| view! {
                                                    <option value=l.id.clone() selected=cur == l.id>{e.std_label(&l.id)}</option>
                                                }).collect_view()}
                                            </optgroup>
                                        }
                                    }).collect_view()}
                                </select>
                            </label>
                            <label>{e.luminaire.clone()}" "
                                <select class="floor-em-luminaire" style="max-width: 16em;" on:change=move |ev| { let v = event_target_value(&ev); update_em(&move |c| c.luminaire = v.clone()); }>
                                    {lum_opts.into_iter().map(|(v, name)| { let sel = v == cur_lum; view! { <option value=v selected=sel>{name}</option> } }).collect_view()}
                                </select>
                            </label>
                            <label>{e.flux.clone()}" "
                                <input class="floor-em-flux" type="number" min="1" step="10" style="width: 6em;"
                                    placeholder=move || em.get().0.map(|o| format!("{:.0}", o.flux)).unwrap_or_default()
                                    prop:value=cfg.flux_lm.map(|v| format!("{v:.0}")).unwrap_or_default()
                                    on:change=move |ev| { let v = event_target_value(&ev).parse::<f64>().ok().filter(|v| *v > 0.0); update_em(&move |c| c.flux_lm = v); } />
                            </label>
                            <label>{e.height.clone()}" "
                                <input class="floor-em-height" type="number" min="1.5" max="20" step="0.1" style="width: 5em;"
                                    placeholder=move || fc.floor.with(|f| f.as_ref().map(|f| format!("{:.2}", f.height)).unwrap_or_default())
                                    prop:value=cfg.height.map(|v| format!("{v:.2}")).unwrap_or_default()
                                    on:change=move |ev| { let v = event_target_value(&ev).parse::<f64>().ok().filter(|v| *v > 0.5); update_em(&move |c| c.height = v); } />
                            </label>
                            <label>{e.mf.clone()}" "
                                <input class="floor-em-mf" type="number" min="0.3" max="1" step="0.05" style="width: 4.5em;" prop:value=format!("{:.2}", cfg.maintenance_factor)
                                    on:change=move |ev| { if let Ok(v) = event_target_value(&ev).parse::<f64>() { update_em(&move |c| c.maintenance_factor = v.clamp(0.3, 1.0)); } } />
                            </label>
                        </div>
                        <p class="zonal-sensors-hint" style="margin: 2px 0;">{e.std_note(&cfg.standard)}</p>
                        // routes
                        <div style="display: flex; gap: 8px; flex-wrap: wrap; align-items: center; font-size: 0.85rem; margin: 6px 0;">
                            <button class=move || format!("btn {} floor-em-route", if tool.get() == Tool::Route { "btn-primary" } else { "btn-secondary" })
                                on:click=move |_| { wip.set(Vec::new()); tool.set(if tool.get_untracked() == Tool::Route { Tool::None } else { Tool::Route }); status.set(Some((false, em_t().route_hint))); }>{e.draw_route.clone()}</button>
                            {move || (tool.get() == Tool::Route).then(|| view! {
                                <button class="btn btn-primary floor-em-finish" disabled=move || wip.with(|w| w.len() < 2) on:click=move |_| finish_route()>{em_t().finish}</button>
                            })}
                            <label>{e.width.clone()}" "
                                <input class="floor-em-width" type="number" min="0.6" max="10" step="0.1" style="width: 4.5em;" prop:value=move || format!("{:.1}", route_width.get())
                                    on:change=move |ev| { if let Ok(v) = event_target_value(&ev).parse::<f64>() { route_width.set(v.clamp(0.6, 10.0)); } } /></label>
                            {per_place.then(|| { let e = e.clone(); view! {
                                <label>{e.place.clone()}" "
                                    <select class="floor-em-place" on:change=move |ev| { route_place.set(PlaceCategory::from_key(&event_target_value(&ev)).unwrap_or_default()); }>
                                        {[PlaceCategory::EscapeCorridor, PlaceCategory::StairsOrRefuge].into_iter().map(|pl| view! {
                                            <option value=pl.key() selected=move || route_place.get() == pl>{super::zonal_emergency::place_label(&e, pl)}</option>
                                        }).collect_view()}
                                    </select></label>
                            }})}
                        </div>
                        // points of emphasis
                        <div style="display: flex; gap: 6px; flex-wrap: wrap; align-items: center; font-size: 0.85rem; margin: 6px 0;">
                            <span>{e.points.clone()}":"</span>
                            {super::zonal_emergency::POINT_KINDS.into_iter().filter(|k| lims.checks_kind(*k) || *k == EmphasisKind::Exit).map(|k| {
                                let e = e.clone();
                                view! {
                                    <button class=move || format!("btn {} floor-em-point-tool", if tool.get() == Tool::Point(k) { "btn-primary" } else { "btn-secondary" })
                                        data-kind=format!("{k:?}") title=super::zonal_emergency::kind_label(&e, k)
                                        on:click=move |_| { tool.set(Tool::Point(k)); status.set(Some((false, em_t().point_hint))); }>
                                        {format!("{} {}", super::zonal_emergency::kind_icon(k), super::zonal_emergency::kind_label(&e, k))}
                                    </button>
                                }
                            }).collect_view()}
                        </div>
                        // what is drawn
                        <div class="floor-em-items" style="display: flex; flex-wrap: wrap; gap: 4px 12px; font-size: 0.82rem;">
                            {cfg.routes.iter().enumerate().map(|(i, r)| {
                                let len: f64 = r.path.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum();
                                view! {
                                    <span class="floor-em-route-item">{format!("🟩 {} {} · {:.1} m · {:.1} m", e.routes.clone(), r.name, len, r.width)}
                                        " "<button class="btn btn-secondary" style="padding: 0 6px;" title=e.remove.clone()
                                            on:click=move |_| update_em(&move |c| { if i < c.routes.len() { c.routes.remove(i); } })>"✕"</button></span>
                                }
                            }).collect_view()}
                            {cfg.points.iter().enumerate().map(|(i, p)| {
                                let label = format!("{} {}", super::zonal_emergency::kind_icon(p.kind), super::zonal_emergency::kind_label(&e, p.kind));
                                view! {
                                    <span class="floor-em-point-item">{label}
                                        " "<button class="btn btn-secondary" style="padding: 0 6px;" title=e.remove.clone()
                                            on:click=move |_| update_em(&move |c| { if i < c.points.len() { c.points.remove(i); } })>"✕"</button></span>
                                }
                            }).collect_view()}
                        </div>
                        <div style="display: flex; gap: 6px; margin: 8px 0 4px;">
                            <button class=move || format!("btn {} floor-em-view-normal", if !em_view.get() { "btn-primary" } else { "btn-secondary" }) on:click=move |_| em_view.set(false)>{e.view_normal.clone()}</button>
                            <button class=move || format!("btn {} floor-em-view-emergency", if em_view.get() { "btn-primary" } else { "btn-secondary" }) on:click=move |_| em_view.set(true)>{e.view_emergency.clone()}</button>
                        </div>
                    }.into_any()
                }}
                // results
                {move || {
                    let tx = t();
                    let e = em_t();
                    let has = fc.floor.with(|f| f.as_ref().is_some_and(|f| f.emergency.is_some()));
                    if !has {
                        return ().into_any();
                    }
                    let Some(out) = em.get().0 else {
                        return view! { <p class="floor-em-none" style="opacity: 0.75; margin: 4px 0;">{tx.em_none}</p> }.into_any();
                    };
                    let rows: Vec<(String, String, String, Option<bool>)> = out
                        .report
                        .checks
                        .iter()
                        .map(|c| {
                            let mut r = super::zonal_emergency::check_row(&e, &out.report, &out.limits, c);
                            // the room's name for an open area
                            if let eulumdat::emergency::Subject::Area(i) = c.subject {
                                if let Some(a) = out.report.open_areas.get(i) {
                                    r.0 = format!("{} · {}", a.name, r.0);
                                }
                            }
                            r
                        })
                        .collect();
                    let failed = rows.iter().filter(|r| r.3 == Some(false)).count();
                    view! {
                        <p class="floor-em-summary" data-luminaires=out.positions.len().to_string() data-failed=failed.to_string() data-doors=out.doors.len().to_string()
                            style="margin: 6px 0; font-weight: 600;">
                            {fill(&tx.em_summary, &[("{n}", out.positions.len().to_string()), ("{doors}", out.doors.len().to_string())])}
                            " · "
                            <span style=if failed == 0 { "color: #16a34a;" } else { "color: #d1242f;" }>
                                {if failed == 0 { tx.em_all_pass.clone() } else { fill(&tx.em_not_met, &[("{n}", failed.to_string())]) }}
                            </span>
                        </p>
                        <div style="overflow-x: auto;">
                        <table class="floor-em-checks" style="border-collapse: collapse; font-size: 0.82rem; width: 100%;">
                            <thead><tr>
                                <th style="text-align: left; padding: 3px 6px;">{e.col_what.clone()}</th>
                                <th style="text-align: right; padding: 3px 6px;">{e.col_value.clone()}</th>
                                <th style="text-align: right; padding: 3px 6px;">{e.col_required.clone()}</th>
                                <th></th>
                            </tr></thead>
                            <tbody>
                                {rows.into_iter().map(|(what, value, req, pass)| view! {
                                    <tr class="floor-em-check" data-pass=pass.map(|p| p.to_string()).unwrap_or_default()>
                                        <td style="padding: 2px 6px;">{what}</td>
                                        <td style="padding: 2px 6px; text-align: right;">{value}</td>
                                        <td style="padding: 2px 6px; text-align: right;">{req}</td>
                                        <td style=format!("padding: 2px 6px; color: {};", match pass { Some(true) => "#16a34a", Some(false) => "#d1242f", None => "inherit" })>
                                            {match pass { Some(true) => "✓", Some(false) => "✗", None => "" }}</td>
                                    </tr>
                                }).collect_view()}
                            </tbody>
                        </table>
                        </div>
                    }.into_any()
                }}
            </details>
            // the floor in 3D
            <div class="floor-3d" style="border: 1px solid var(--border, #d0d7de); border-radius: 6px; padding: 6px 10px; display: flex; flex-direction: column; gap: 6px;">
                <strong>{move || t().d3_title}</strong>
                <span class="zonal-sensors-hint">{move || t().d3_note}</span>
                <div style="display: flex; gap: 8px; flex-wrap: wrap; align-items: center; font-size: 0.85rem;">
                    <label>{move || t().d3_height}" "
                        <input class="floor-3d-height" type="number" min="2" max="20" step="0.05" style="width: 5em;"
                            prop:value=move || fc.floor.with(|f| f.as_ref().map(|f| format!("{:.2}", f.height)).unwrap_or_default())
                            on:change=move |ev| { if let Ok(h) = event_target_value(&ev).parse::<f64>() { fc.floor.update(|f| if let Some(f) = f.as_mut() { f.height = h.clamp(2.0, 20.0); }); } } />
                    </label>
                    <button class="btn btn-primary floor-3d-scene" disabled=move || fc.floor.with(|f| f.as_ref().is_none_or(|f| f.rooms.is_empty())) on:click=open_scene>{move || t().d3_light_scene}</button>
                    {has_ifc.then(|| view! { <button class="btn btn-secondary floor-3d-ifc" disabled=move || fc.floor.with(|f| f.as_ref().is_none_or(|f| f.rooms.is_empty())) on:click=download_ifc>{move || t().d3_ifc}</button> })}
                    <button class="btn btn-secondary floor-3d-glb" disabled=move || fc.floor.with(|f| f.as_ref().is_none_or(|f| f.rooms.is_empty())) on:click=download_glb>{move || t().d3_glb}</button>
                    <button class="btn btn-secondary floor-3d-obj" disabled=move || fc.floor.with(|f| f.as_ref().is_none_or(|f| f.rooms.is_empty())) on:click=download_obj>{move || t().d3_obj}</button>
                </div>
            </div>
            // the rooms
            {move || {
                let tx = t();
                let rooms = fc.floor.with(|f| f.as_ref().map(|f| f.rooms.clone()).unwrap_or_default());
                if rooms.is_empty() {
                    return view! { <p class="floor-empty" style="opacity: 0.75;">{tx.no_rooms}</p> }.into_any();
                }
                let res = results.get();
                let tot = totals.get();
                let opts = luminaire_options();
                view! {
                    <div style="overflow-x: auto;">
                    <table class="floor-table" style="border-collapse: collapse; font-size: 0.85rem; width: 100%;">
                        <thead><tr>
                            {[&tx.col_room, &tx.col_type, &tx.col_area, &tx.col_height, &tx.col_luminaire, &tx.col_count, &tx.col_em, &tx.col_u0, &tx.col_power, &tx.col_lpd].into_iter().map(|h| view! { <th style="text-align: left; padding: 4px 6px; border-bottom: 1px solid var(--border, #d0d7de);">{h.clone()}</th> }).collect_view()}
                            <th></th>
                        </tr></thead>
                        <tbody>
                        {rooms.into_iter().map(|r| {
                            let id = r.id.clone();
                            let p = r.params();
                            let sum = res.iter().find(|x| x.0 == r.id).map(|x| x.1.clone());
                            let ok = sum.as_ref().map(|s| s.meets());
                            let (id1, id2, id3, id4, id5, id6, id7) = (id.clone(), id.clone(), id.clone(), id.clone(), id.clone(), id.clone(), id.clone());
                            let row_id = id.clone();
                            let lum_sel = r.luminaire.clone().unwrap_or_default();
                            let opts = opts.clone();
                            let preset_idx = p.preset.index();
                            view! {
                                <tr class="floor-row" data-room=row_id data-ok=ok.map(|o| o.to_string()).unwrap_or_default()
                                    style=move || format!("background: {};", if selected.get().as_deref() == Some(id1.as_str()) { "rgba(31,111,235,0.08)" } else { "transparent" })
                                    on:click=move |_| selected.set(Some(id2.clone()))>
                                    <td style="padding: 3px 6px; white-space: nowrap;"><input class="floor-room-name" type="text" style="width: 11em;" prop:value=r.name.clone()
                                        on:change=move |ev| { let v = event_target_value(&ev); let id = id3.clone(); fc.floor.update(|f| if let Some(r) = f.as_mut().and_then(|f| f.rooms.iter_mut().find(|r| r.id == id)) { r.name = v; }); } />
                                        {(!r.fixtures.is_empty()).then(|| {
                                            let tx = t();
                                            let names: Vec<String> = r.fixtures.iter().map(|f| fixture_name(&tx, &f.kind)).collect();
                                            let icons: String = r.fixtures.iter().map(|f| fixture_icon(&f.kind)).collect::<Vec<_>>().join("");
                                            let kinds: String = r.fixtures.iter().map(|f| f.kind.clone()).collect::<Vec<_>>().join(",");
                                            let title = fill(&tx.fx_title, &[("{list}", names.join(", "))]);
                                            view! { <span class="floor-room-fixtures" data-kinds=kinds title=title style="margin-left: 4px; font-size: 0.85rem; cursor: help;">{icons}</span> }
                                        })}</td>
                                    <td style="padding: 3px 6px;"><select class="floor-room-type" on:change=move |ev| {
                                        let Some(preset) = event_target_value(&ev).parse::<usize>().ok().and_then(|i| RoomPreset::all().get(i).copied()) else { return };
                                        let id = id4.clone();
                                        fc.floor.update(|f| if let Some(r) = f.as_mut().and_then(|f| f.rooms.iter_mut().find(|r| r.id == id)) {
                                            let old = r.params();
                                            let mut p = RoomParams::of_preset(preset);
                                            p.height = old.height;
                                            p.suspension = p.suspension.min((old.height - p.workplane - 0.5).max(0.0));
                                            p.fixed = old.fixed;
                                            p.rest = old.rest;
                                            let outline = r.outline.clone();
                                            r.set_outline(outline, p);
                                        });
                                    }>
                                        {RoomPreset::all().iter().enumerate().map(|(i, pr)| view! { <option value=i.to_string() selected=i == preset_idx>{pr.label()}</option> }).collect_view()}
                                    </select></td>
                                    <td style="padding: 3px 6px; text-align: right;">{format!("{:.1}", r.area())}</td>
                                    <td style="padding: 3px 6px;"><input class="floor-room-height" type="number" step="0.05" min="2" max="20" style="width: 4.5em;" prop:value=format!("{:.2}", p.height)
                                        on:change=move |ev| {
                                            let Ok(h) = event_target_value(&ev).parse::<f64>() else { return };
                                            let id = id5.clone();
                                            fc.floor.update(|f| if let Some(r) = f.as_mut().and_then(|f| f.rooms.iter_mut().find(|r| r.id == id)) {
                                                let mut p = r.params();
                                                p.height = h.clamp(2.0, 20.0);
                                                p.suspension = p.suspension.min((p.height - p.workplane - 0.3).max(0.0));
                                                r.design = p.to_query();
                                            });
                                        } /></td>
                                    <td style="padding: 3px 6px;"><select class="floor-room-luminaire" style="max-width: 14em;" on:change=move |ev| {
                                        let v = event_target_value(&ev);
                                        let id = id6.clone();
                                        fc.floor.update(|f| if let Some(r) = f.as_mut().and_then(|f| f.rooms.iter_mut().find(|r| r.id == id)) { r.luminaire = (!v.is_empty()).then_some(v); });
                                    }>
                                        {opts.into_iter().map(|(v, name)| { let sel = v == lum_sel; view! { <option value=v selected=sel>{name}</option> } }).collect_view()}
                                    </select></td>
                                    <td class="floor-room-count" style="padding: 3px 6px; text-align: right;">{sum.as_ref().map(|s| s.count.to_string()).unwrap_or_default()}</td>
                                    <td class="floor-room-em" style=format!("padding: 3px 6px; text-align: right; color: {};", match ok { Some(true) => "#16a34a", Some(false) => "#d1242f", None => "inherit" })>
                                        {sum.as_ref().map(|s| format!("{:.0} / {:.0}", s.achieved, s.target)).unwrap_or_default()}</td>
                                    <td style="padding: 3px 6px; text-align: right;">{sum.as_ref().and_then(|s| s.uniformity).map(|u| format!("{u:.2}")).unwrap_or_default()}</td>
                                    <td style="padding: 3px 6px; text-align: right;">{sum.as_ref().map(|s| format!("{:.0}", s.watts)).unwrap_or_default()}</td>
                                    <td style="padding: 3px 6px; text-align: right;">{sum.as_ref().map(|s| format!("{:.2}", s.lpd())).unwrap_or_default()}</td>
                                    <td style="padding: 3px 6px; white-space: nowrap;">
                                        <button class="btn btn-secondary floor-design" style="padding: 1px 8px;" on:click=move |ev| { ev.stop_propagation(); design(id7.clone()); }>{tx.design_room.clone()}</button>
                                        " "
                                        <button class="btn btn-secondary floor-remove" style="padding: 1px 6px;" title=tx.remove_room.clone()
                                            on:click=move |ev| { ev.stop_propagation(); let id = id.clone(); fc.floor.update(|f| if let Some(f) = f.as_mut() { f.rooms.retain(|r| r.id != id); }); }>"🗑"</button>
                                    </td>
                                </tr>
                            }
                        }).collect_view()}
                        </tbody>
                        <tfoot><tr class="floor-totals" data-rooms=tot.rooms.to_string() data-count=tot.count.to_string() data-watts=format!("{:.0}", tot.watts)
                            style="font-weight: 600; border-top: 1px solid var(--border, #d0d7de);">
                            <td style="padding: 4px 6px;">{tx.totals.clone()}</td>
                            <td></td>
                            <td style="padding: 4px 6px; text-align: right;">{format!("{:.1}", tot.area)}</td>
                            <td></td><td></td>
                            <td style="padding: 4px 6px; text-align: right;">{tot.count.to_string()}</td>
                            <td style="padding: 4px 6px; text-align: right;">{if tot.below_target > 0 { format!("✗ {}", tot.below_target) } else { "✓".to_string() }}</td>
                            <td></td>
                            <td style="padding: 4px 6px; text-align: right;">{format!("{:.0}", tot.watts)}</td>
                            <td style="padding: 4px 6px; text-align: right;">{format!("{:.2}", tot.lpd())}</td>
                            <td></td>
                        </tr></tfoot>
                    </table>
                    </div>
                }.into_any()
            }}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_follow_the_floors_changes() {
        let d = Drawing::from_dxf(include_bytes!(
            "../../../eulumdat-digitize/tests/fixtures/floorplan/floor_mm.dxf"
        ))
        .unwrap();
        let mut r = first_placement(&d, "dxf", "doc".into());
        assert_eq!(r.scale_from, "units:mm");
        let base = hidden_of(&d, &r);
        r.shown_layers.push("A-FURN".into());
        let h = hidden_of(&d, &r);
        let furn = d.layers.iter().position(|l| l.name == "A-FURN").unwrap();
        assert!(base[furn] && !h[furn]);
        assert_eq!(d.source, eulumdat_digitize::floorplan::Source::Dxf);
    }
}
