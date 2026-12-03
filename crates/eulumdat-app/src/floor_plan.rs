//! A floor plan for the Interior designer's whole floor: the file (DXF, PDF,
//! SVG, a picture or a scanned page) read as a drawing, where it lies on the
//! floor (scale, turn, offset, a stretch from written dimensions), the
//! layers shown, what the floor view draws under its rooms (the plan with
//! its picture), a building model's storey as a floor, and the floor's
//! report. Moved from the web's floor view; pictures are decoded here (the
//! image crate), so every shell reads them the same way.

use std::sync::Arc;

use eulumdat::emergency::{EmphasisKind, EmphasisPoint};
use eulumdat::zonal::floor::{FloorFixture, PlanStretch, PlanText};
use eulumdat::zonal::{
    FloorDesign, FloorEmergency, FloorPlanRef, FloorRoom, FloorTotals, RoomSummary,
};
use eulumdat_digitize::floorplan::dims::{AxisMap, Stretch};
use eulumdat_digitize::floorplan::{self, Drawing, Placement, PlanDimensions, ScaleSource};
use eulumdat_digitize::pdf::ImageData;

use crate::ui::fill;

/// The files a floor plan is read from.
pub const PLAN_FILES: [&str; 9] = [
    ".dxf", ".pdf", ".svg", ".png", ".jpg", ".jpeg", ".webp", ".ifc", ".dwg",
];

/// A plan file read: its drawing and, for a picture or a scan, the picture
/// itself (a data URL for the underlay).
#[derive(Clone)]
pub struct PlanSource {
    pub name: String,
    pub drawing: Drawing,
    pub picture: Option<Arc<String>>,
}

/// What kind of plan a file is: `dxf`, `pdf`, `svg`, `ifc`, `dwg`, else a
/// picture.
pub fn kind_of(name: &str) -> &'static str {
    let l = name.to_lowercase();
    if l.ends_with(".dxf") {
        "dxf"
    } else if l.ends_with(".pdf") {
        "pdf"
    } else if l.ends_with(".svg") {
        "svg"
    } else if l.ends_with(".ifc") {
        "ifc"
    } else if l.ends_with(".dwg") {
        "dwg"
    } else {
        "picture"
    }
}

/// The layers hidden: the drawing's defaults with the floor's changes.
pub fn hidden_of(d: &Drawing, r: &FloorPlanRef) -> Vec<bool> {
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

pub fn placement_of(r: &FloorPlanRef) -> Placement {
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

pub fn plan_stretch(st: &Stretch) -> PlanStretch {
    PlanStretch {
        x: st.x.knots.clone(),
        x_scale: st.x.scale,
        y: st.y.knots.clone(),
        y_scale: st.y.scale,
    }
}

/// The texts read from the picture back into its drawing.
pub fn with_texts(d: &mut Drawing, texts: &[PlanText]) {
    for t in texts {
        d.add_read_text(&t.text, (t.x0, t.y0, t.x1, t.y1), t.turn);
    }
}

/// "2,97 · 2,97 · 10,48 · 3,60"
pub fn dims_list(pd: &PlanDimensions) -> String {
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
pub fn first_placement(d: &Drawing, kind: &str, document: String) -> FloorPlanRef {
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

/// A picture's file as a data URL for the underlay (PNG and JPEG as they
/// are; anything else drawn again as PNG).
fn data_url(bytes: &[u8], rgba: Option<(&[u8], u32, u32)>) -> Option<String> {
    use base64::Engine as _;
    let b64 = |b: &[u8]| base64::engine::general_purpose::STANDARD.encode(b);
    let mime = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some("image/png")
    } else if bytes.starts_with(&[0xff, 0xd8]) {
        Some("image/jpeg")
    } else {
        None
    };
    match (mime, rgba) {
        (Some(mime), _) => Some(format!("data:{mime};base64,{}", b64(bytes))),
        (None, Some((pixels, w, h))) => {
            let mut png = Vec::new();
            image::codecs::png::PngEncoder::new(&mut png)
                .write_image(pixels, w, h, image::ExtendedColorType::Rgba8)
                .ok()?;
            Some(format!("data:image/png;base64,{}", b64(&png)))
        }
        _ => None,
    }
}

use image::ImageEncoder as _;

/// Longest side a plan picture is read at (a larger scan is scaled down:
/// its walls stay, its pixels would fill the memory).
pub const PICTURE_MAX_SIDE: u32 = 6000;

/// A picture decoded: straight RGBA, width, height (within
/// [`PICTURE_MAX_SIDE`]).
fn decode(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32), String> {
    let picture = image::load_from_memory(bytes).map_err(|e| e.to_string())?;
    let (w, h) = (picture.width(), picture.height());
    let picture = if w.max(h) > PICTURE_MAX_SIDE {
        picture.resize(
            PICTURE_MAX_SIDE,
            PICTURE_MAX_SIDE,
            image::imageops::FilterType::Triangle,
        )
    } else {
        picture
    };
    let rgba = picture.to_rgba8();
    let (w, h) = rgba.dimensions();
    Ok((rgba.into_raw(), w, h))
}

/// Read a plan file (bytes) into a drawing; `page` of a PDF.
pub fn read_plan(name: &str, bytes: &[u8], page: usize) -> Result<PlanSource, String> {
    let mut picture = None;
    let drawing = match kind_of(name) {
        "dxf" => Drawing::from_dxf(bytes).map_err(|e| e.to_string())?,
        "dwg" => return Err(eulumdat_digitize::dxf::DxfError::Dwg.to_string()),
        "svg" => Drawing::from_svg(&String::from_utf8_lossy(bytes))?,
        "ifc" => return Err("an IFC model is read as a building".into()),
        "pdf" => {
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
                    let decoded = match &im.data {
                        ImageData::Jpeg(jpeg) => decode(jpeg).ok().map(|(px, w, h)| {
                            let url = data_url(jpeg, None);
                            (px, w, h, url)
                        }),
                        ImageData::Rgb(rgb) => {
                            let px: Vec<u8> = rgb
                                .as_chunks::<3>()
                                .0
                                .iter()
                                .flat_map(|c| [c[0], c[1], c[2], 255])
                                .collect();
                            let url = data_url(&[], Some((&px, im.width, im.height)));
                            Some((px, im.width, im.height, url))
                        }
                        ImageData::Unsupported(_) => None,
                    };
                    if let Some((px, w, h, url)) = decoded {
                        d.add_picture(&px, w as usize, h as usize, 4, (im.x0, im.y0, im.x1, im.y1));
                        picture = url.map(Arc::new);
                    }
                }
            }
            d
        }
        _ => {
            let (px, w, h) = decode(bytes)?;
            picture = data_url(bytes, Some((&px, w, h))).map(Arc::new);
            Drawing::from_picture(&px, w as usize, h as usize, 4)
        }
    };
    Ok(PlanSource {
        name: name.to_string(),
        drawing,
        picture,
    })
}

/// The drawing's lines in floor metres, `px` metres wide per pixel of the
/// line widths the digitizer draws with (1.2 px for drawn widths, 0.8 px for
/// hairlines): SVG renderers without non-scaling strokes (resvg) draw them
/// in the world's units.
pub fn lines_svg(src: &PlanSource, r: &FloorPlanRef, px: f64, stroke: &str) -> String {
    let hid = hidden_of(&src.drawing, r);
    let pl = placement_of(r);
    floorplan::underlay_svg(&src.drawing, &pl, &hid, stroke)
        .replace(" vector-effect=\"non-scaling-stroke\"", "")
        .replace(
            "stroke-width=\"1.2\"",
            &format!("stroke-width=\"{:.4}\"", 1.2 * px),
        )
        .replace(
            "stroke-width=\"0.8\"",
            &format!("stroke-width=\"{:.4}\"", 0.8 * px),
        )
}

/// What the floor view draws under its rooms: the plan's picture (placed,
/// in tiles between a stretch's knots) and lines, in floor metres, at the
/// plan's opacity, and the dimensions it was sized by (green); `px` = metres
/// per pixel the lines are drawn for.
pub fn underlay_svg(
    src: &PlanSource,
    r: &FloorPlanRef,
    dims: Option<&PlanDimensions>,
    px: f64,
) -> String {
    let pl = placement_of(r);
    let mut s = lines_svg(src, r, px, "#5b6472");
    if let (Some(url), Some(ink)) = (&src.picture, &src.drawing.ink) {
        let (x0, y0, x1, y1) = ink.frame;
        let pic = match &pl.stretch {
            None => format!(
                "<g transform=\"translate({} {}) rotate({}) scale({})\"><image href=\"{url}\" x=\"{x0}\" y=\"{y0}\" width=\"{}\" height=\"{}\" preserveAspectRatio=\"none\"/></g>",
                pl.offset.0, pl.offset.1, pl.rotation_deg, pl.metres_per_unit, x1 - x0, y1 - y0
            ),
            // not to scale: the picture in tiles between the knots, each
            // stretched to its metres
            Some(st) => {
                let cuts = |m: &AxisMap, a: f64, b: f64| {
                    let mut v = vec![a.min(b)];
                    v.extend(
                        m.knots
                            .iter()
                            .map(|k| k.0)
                            .filter(|&u| u > a.min(b) && u < a.max(b)),
                    );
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
                            mx1 - mx0,
                            my1 - my0,
                            wx[0],
                            wy[0],
                            wx[1] - wx[0],
                            wy[1] - wy[0],
                            x1 - x0,
                            y1 - y0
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
    if let Some(sc) = dims.and_then(|d| d.scale.as_ref()) {
        for d in &sc.used {
            let (a, b) = if d.along_x {
                (pl.apply((d.from, d.at)), pl.apply((d.to, d.at)))
            } else {
                (pl.apply((d.at, d.from)), pl.apply((d.at, d.to)))
            };
            s.push_str(&format!(
                "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"#16a34a\" stroke-width=\"{:.4}\" opacity=\"0.8\"/>",
                a.0,
                a.1,
                b.0,
                b.1,
                3.0 * px
            ));
        }
    }
    format!("<g opacity=\"{}\">{s}</g>", r.opacity)
}

/// The floor's extents in metres: the plan's (placed) and the rooms'.
pub fn bounds(
    src: Option<&PlanSource>,
    r: Option<&FloorPlanRef>,
    rooms: &[FloorRoom],
) -> Option<(f64, f64, f64, f64)> {
    let mut b = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    let mut add = |p: (f64, f64)| b = (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1));
    if let (Some(src), Some(r)) = (src, r) {
        let hid = hidden_of(&src.drawing, r);
        let pl = placement_of(r);
        if let Some((x0, y0, x1, y1)) = src.drawing.extents(&hid) {
            for c in [(x0, y0), (x1, y0), (x1, y1), (x0, y1)] {
                add(pl.apply(c));
            }
        }
    }
    for room in rooms {
        room.outline.iter().for_each(|p| add(*p));
    }
    (b.0 < b.2).then_some(b)
}

/// A fixture's sign on the plan.
pub fn fixture_icon(kind: &str) -> &'static str {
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
pub fn fixture_name(t: &eulumdat_i18n::ZonalFloor, kind: &str) -> String {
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

/// A room's fill on the plan: its target met (green), not (red), not
/// designed yet (grey).
pub fn status_fill(s: Option<&RoomSummary>) -> &'static str {
    match s {
        Some(s) if s.meets() => "#22a05a38",
        Some(_) => "#dc463238",
        None => "#78788c2e",
    }
}

/// Rooms found on a plan as rooms of the floor (not where a room is
/// already); how many were added.
pub fn add_found(
    floor: &mut FloorDesign,
    found: Vec<floorplan::rooms::RoomOutline>,
    unnamed: &str,
) -> usize {
    let mut added = 0;
    for r in found {
        let n = r.polygon.len().max(1) as f64;
        let c = r
            .polygon
            .iter()
            .fold((0.0, 0.0), |a, p| (a.0 + p.0 / n, a.1 + p.1 / n));
        if floor
            .rooms
            .iter()
            .any(|o| floorplan::rooms::inside(&o.outline, c))
        {
            continue;
        }
        let id = floor.next_room_id();
        let k = floor.rooms.len() + 1;
        let name = r
            .name
            .clone()
            .unwrap_or_else(|| fill(unnamed, &[("{n}", k.to_string())]));
        let height = r.stated_height.unwrap_or(floor.height);
        let fixtures = r
            .fixtures
            .iter()
            .map(|f| FloorFixture {
                kind: f.kind.id().to_string(),
                outline: f.polygon.clone(),
            })
            .collect();
        floor.rooms.push(FloorRoom::with_fixtures(
            &id, &name, r.polygon, height, fixtures,
        ));
        added += 1;
    }
    added
}

/// A building model's storey as a floor: its rooms (outline, height, the
/// luminaires' positions and suspension), its doors and exits; and the
/// photometries its rooms use (index, name, LDT text) for the project,
/// each room naming its most used one by index (`room.luminaire` =
/// `"ifc:<index>"`, which the caller replaces by the project's item id).
pub fn storey_floor(
    b: &eulumdat_ifc::Building,
    storey: Option<usize>,
    file: &str,
    id: &str,
    standard: &str,
) -> (FloorDesign, Vec<(usize, String, String)>) {
    use std::collections::HashMap;
    let plans = b.storey_plans(storey);
    let name = b
        .storeys
        .get(storey.unwrap_or(0))
        .map(|st| st.name.clone())
        .unwrap_or_else(|| file.to_string());
    let mut f = FloorDesign::new(id, &name);
    let mut used: Vec<usize> = Vec::new();
    for sr in &plans {
        let outline: Vec<(f64, f64)> = sr
            .plan
            .outline
            .iter()
            .map(|&(x, y)| (x + sr.offset.0, y + sr.offset.1))
            .collect();
        let rid = f.next_room_id();
        let mut room = FloorRoom::new(&rid, &sr.plan.name, outline, sr.plan.height.max(2.0));
        let normal: Vec<_> = sr.plan.luminaires.iter().filter(|l| !l.emergency).collect();
        if !normal.is_empty() {
            let mut p = room.params();
            p.fixed = Some(normal.iter().map(|l| (l.x, l.y)).collect());
            let mut z: Vec<f64> = normal.iter().map(|l| l.z).collect();
            z.sort_by(f64::total_cmp);
            p.suspension = (sr.plan.height - z[z.len() / 2]).max(0.0);
            room.design = p.to_query();
            let mut counts: HashMap<usize, usize> = HashMap::new();
            for l in &normal {
                if let Some(ph) = l.photometry {
                    *counts.entry(ph).or_default() += 1;
                }
            }
            if let Some((ph, _)) = counts.into_iter().max_by_key(|c| (c.1, usize::MAX - c.0)) {
                room.luminaire = Some(format!("ifc:{ph}"));
                if !used.contains(&ph) {
                    used.push(ph);
                }
            }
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
                let facing =
                    crate::emergency_plan::facing_from_walls(&room, c.0, c.1).rem_euclid(360.0);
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
        let mut e = FloorEmergency::new(standard);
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
    let photometries = used
        .into_iter()
        .filter_map(|ph| {
            let p = b.photometries.get(ph)?;
            Some((ph, p.name.trim().to_string(), p.ldt.clone()))
        })
        .collect();
    (f, photometries)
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

/// A zip of `files` (name, bytes), stored without compression (an OBJ
/// model with its materials; no zip crate needed).
pub fn zip_stored(files: &[(&str, &[u8])]) -> Vec<u8> {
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

/// A route in the report's picture: its centre line, width (m), passed.
pub type ReportRoute = (Vec<(f64, f64)>, f64, bool);

/// The escape routes of a floor in its report: the section's title, the
/// summary line, the checks, and what the plan picture draws (routes with
/// their width and pass, doors, emergency luminaires).
pub struct ReportEscape {
    pub title: String,
    pub summary: String,
    pub headings: [String; 3],
    pub rows: Vec<(String, String, String, Option<bool>)>,
    pub routes: Vec<ReportRoute>,
    pub doors: Vec<((f64, f64), (f64, f64))>,
    pub luminaires: Vec<(f64, f64)>,
}

/// Typst text, its markup escaped.
fn esc(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('#', "\\#")
        .replace('$', "\\$")
        .replace('*', "\\*")
        .replace('_', "\\_")
        .replace('@', "\\@")
        .replace('<', "\\<")
}

/// One room's line of the floor's report and table.
pub struct ReportRoom<'a> {
    pub room: &'a FloorRoom,
    pub luminaire: String,
    pub summary: Option<&'a RoomSummary>,
    pub positions: &'a [(f64, f64)],
}

/// The plan's lines as the report draws them under the rooms.
pub fn report_underlay(src: &PlanSource, r: &FloorPlanRef) -> String {
    lines_svg(src, r, 0.03, "#666")
}

/// The floor report as Typst: the plan with its rooms and luminaires, the
/// totals, the rooms' table. Its file name too.
pub fn report_typst(
    t: &eulumdat_i18n::ZonalFloor,
    floor: &FloorDesign,
    rooms: &[ReportRoom<'_>],
    totals: &FloorTotals,
    underlay: Option<String>,
    escape: Option<&ReportEscape>,
) -> (String, String) {
    let svg = {
        let (x0, y0, x1, y1) = floor
            .rooms
            .iter()
            .flat_map(|r| r.outline.iter())
            .fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |b, p| {
                (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1))
            });
        let (x0, y0, x1, y1) = if x0 < x1 {
            (x0, y0, x1, y1)
        } else {
            (0.0, 0.0, 10.0, 10.0)
        };
        let (w, h) = ((x1 - x0).max(1.0) + 2.0, (y1 - y0).max(1.0) + 2.0);
        let mut s = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {w} {h}\" width=\"{}\" height=\"{}\">",
            x0 - 1.0,
            y0 - 1.0,
            w * 20.0,
            h * 20.0
        );
        if let Some(u) = underlay {
            s.push_str(&format!("<g opacity=\"0.45\">{u}</g>"));
        }
        for r in rooms {
            let pts: Vec<String> = r
                .room
                .outline
                .iter()
                .map(|p| format!("{:.3},{:.3}", p.0, p.1))
                .collect();
            s.push_str(&format!(
                "<polygon points=\"{}\" fill=\"{}\" stroke=\"#333\" stroke-width=\"0.05\"/>",
                pts.join(" "),
                status_fill(r.summary)
            ));
            for (x, y) in r.positions {
                s.push_str(&format!("<circle cx=\"{x:.3}\" cy=\"{y:.3}\" r=\"0.15\" fill=\"#f2b632\" stroke=\"#6b4e00\" stroke-width=\"0.03\"/>"));
            }
            let n = r.room.outline.len().max(1) as f64;
            let (cx, cy) = r
                .room
                .outline
                .iter()
                .fold((0.0, 0.0), |a, p| (a.0 + p.0 / n, a.1 + p.1 / n));
            s.push_str(&format!(
                "<text x=\"{cx:.3}\" y=\"{cy:.3}\" font-size=\"0.45\" text-anchor=\"middle\" font-family=\"sans-serif\">{}</text>",
                r.room.name.replace('&', "&amp;").replace('<', "&lt;")
            ));
        }
        // escape routes, doors, emergency luminaires
        if let Some(e) = escape {
            for (path, width, ok) in &e.routes {
                let pts: Vec<String> = path
                    .iter()
                    .map(|p| format!("{:.3},{:.3}", p.0, p.1))
                    .collect();
                s.push_str(&format!(
                    "<polyline points=\"{}\" fill=\"none\" stroke=\"{}\" stroke-opacity=\"0.35\" stroke-width=\"{width:.3}\" stroke-linejoin=\"round\"/>",
                    pts.join(" "),
                    if *ok { "#00924a" } else { "#d1242f" }
                ));
            }
            for (a, b) in &e.doors {
                s.push_str(&format!(
                    "<line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"#d97706\" stroke-width=\"0.12\"/>",
                    a.0, a.1, b.0, b.1
                ));
            }
            for (x, y) in &e.luminaires {
                s.push_str(&format!(
                    "<rect x=\"{:.3}\" y=\"{:.3}\" width=\"0.4\" height=\"0.4\" fill=\"#fff\" stroke=\"#00924a\" stroke-width=\"0.05\"/><text x=\"{x:.3}\" y=\"{:.3}\" font-size=\"0.3\" text-anchor=\"middle\" font-family=\"sans-serif\" fill=\"#00924a\">E</text>",
                    x - 0.2,
                    y - 0.2,
                    y + 0.1
                ));
            }
        }
        s.push_str("</svg>");
        s
    };
    let mut typ = String::new();
    typ.push_str("#set page(paper: \"a4\", flipped: true, margin: 1.5cm)\n#set text(size: 9pt)\n");
    typ.push_str(&format!(
        "= {}\n\n",
        esc(&fill(&t.report_title, &[("{name}", floor.name.clone())]))
    ));
    typ.push_str(&format!(
        "{}\n\n",
        esc(&fill(
            &t.report_totals,
            &[
                ("{rooms}", totals.rooms.to_string()),
                ("{area}", format!("{:.1}", totals.area)),
                ("{count}", totals.count.to_string()),
                ("{watts}", format!("{:.0}", totals.watts)),
                ("{lpd}", format!("{:.2}", totals.lpd())),
            ]
        ))
    ));
    typ.push_str(&format!(
        "#align(center)[#image(bytes(\"{}\"), width: 100%)]\n\n",
        svg.replace('\\', "\\\\").replace('"', "\\\"")
    ));
    typ.push_str(&format!("== {}\n\n", esc(&t.report_rooms)));
    typ.push_str(
        "#table(columns: 9, align: (left, left, right, right, left, right, right, right, right),\n",
    );
    for h in [
        &t.col_room,
        &t.col_type,
        &t.col_area,
        &t.col_height,
        &t.col_luminaire,
        &t.col_count,
        &t.col_em,
        &t.col_u0,
        &t.col_lpd,
    ] {
        typ.push_str(&format!("[*{}*], ", esc(h)));
    }
    typ.push('\n');
    for r in rooms {
        let p = r.room.params();
        let (count, em, u0, lpd) = r
            .summary
            .map(|s| {
                (
                    s.count.to_string(),
                    format!("{:.0} / {:.0}", s.achieved, s.target),
                    s.uniformity.map(|u| format!("{u:.2}")).unwrap_or_default(),
                    format!("{:.2}", s.lpd()),
                )
            })
            .unwrap_or_default();
        typ.push_str(&format!(
            "[{}], [{}], [{:.1}], [{:.2}], [{}], [{}], [{}], [{}], [{}],\n",
            esc(&r.room.name),
            esc(p.preset.label()),
            r.room.area(),
            p.height,
            esc(&r.luminaire),
            count,
            em,
            u0,
            lpd
        ));
    }
    typ.push_str(")\n");
    // the escape routes, checked over the floor
    if let Some(e) = escape {
        typ.push_str(&format!(
            "\n== {}\n\n{}\n\n",
            esc(&e.title),
            esc(&e.summary)
        ));
        typ.push_str("#table(columns: 4, align: (left, right, right, center),\n");
        typ.push_str(&format!(
            "[*{}*], [*{}*], [*{}*], [],\n",
            esc(&e.headings[0]),
            esc(&e.headings[1]),
            esc(&e.headings[2])
        ));
        for (what, value, req, pass) in &e.rows {
            typ.push_str(&format!(
                "[{}], [{}], [{}], [{}],\n",
                esc(what),
                esc(value),
                esc(req),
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
        floor.name.replace(|c: char| !c.is_alphanumeric(), "_")
    );
    (file, typ)
}

#[cfg(test)]
mod tests;
