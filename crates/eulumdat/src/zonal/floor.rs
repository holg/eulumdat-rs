//! A floor: the rooms of one storey, each designed like a single room.
//!
//! A [`FloorRoom`] keeps its outline in floor metres (x east, y south, the
//! floor's north-west corner at 0, 0), the luminaire lighting it (a
//! project item id) and its design as the Interior designer's own link
//! query (`preset=…&l=…&w=…&shape=…`, see [`RoomParams`]): the designer
//! edits a room exactly as it edits a single room, and the floor reads the
//! same keys to compute and total all rooms.

use super::compute::{
    compute_ppb_overlay, compute_zonal, LightLossFactor, LuminaireLayout, Reflectances, Room,
    SolveMode, ZonalResult,
};
use super::presets::{LlfPreset, ReflectancePreset, RoomPreset};
use crate::calculations::CuTable;
use crate::emergency::floor::{walls_and_doors, Door, FloorArea};
use crate::emergency::{EmphasisPoint, EscapeRoute, PlaceCategory, Wall};
use crate::Eulumdat;

/// Key of the luminaire grid hand moves belong to ("3x4:12").
pub fn layout_key(layout: &LuminaireLayout) -> String {
    format!("{}x{}:{}", layout.rows, layout.cols, layout.count)
}

/// Luminaires moved by hand: (index in the layout, x, y) in metres.
pub type HandMove = (usize, f64, f64);

/// The design of one room, as the Interior designer keeps it in its link.
#[derive(Debug, Clone, PartialEq)]
pub struct RoomParams {
    pub preset: RoomPreset,
    pub length: f64,
    pub width: f64,
    pub height: f64,
    pub workplane: f64,
    pub suspension: f64,
    pub target: f64,
    pub reflectance_preset: ReflectancePreset,
    pub reflectances: Reflectances,
    pub llf_preset: LlfPreset,
    /// A maintenance factor of one's own (the product of the loss factors,
    /// 0.3 to 1), `mf`: used in place of the preset's when set.
    pub maintenance: Option<f64>,
    pub mode: SolveMode,
    pub count: usize,
    pub lpd: f64,
    /// Outline corners relative to the bounds (0..1), `shape`.
    pub shape: Option<Vec<(f64, f64)>>,
    /// Luminaire positions from a building model (m), `lfix`.
    pub fixed: Option<Vec<(f64, f64)>>,
    /// Luminaires moved by hand: layout key and (index, x, y), `lmove`.
    pub moves: Option<(String, Vec<HandMove>)>,
    /// Every other key of the link (sensors, emergency, observer, view),
    /// kept as it is, in order.
    pub rest: Vec<(String, String)>,
}

/// The smallest maintenance factor a link may ask for.
pub const MAINTENANCE_MIN: f64 = 0.3;

/// Keys [`RoomParams`] reads itself.
const OWN_KEYS: &[&str] = &[
    "preset", "l", "w", "h", "wp", "sus", "target", "refl", "rc", "rw", "rf", "llf", "mf", "mode",
    "count", "lpd", "shape", "lfix", "lmove",
];

fn decode(v: &str) -> String {
    let b = v.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(x) = u8::from_str_radix(&v[i + 1..i + 3], 16) {
                out.push(x);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn encode(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    for c in v.chars() {
        match c {
            '&' | '=' | '%' | '#' | '?' | ' ' => {
                let mut buf = [0u8; 4];
                for b in c.encode_utf8(&mut buf).bytes() {
                    out.push_str(&format!("%{b:02X}"));
                }
            }
            _ => out.push(c),
        }
    }
    out
}

fn pairs(v: &str, sep: char) -> Vec<(f64, f64)> {
    v.split(';')
        .filter_map(|p| {
            let (a, b) = p.split_once(sep)?;
            Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
        })
        .filter(|(a, b): &(f64, f64)| a.is_finite() && b.is_finite())
        .collect()
}

impl RoomPreset {
    /// Position in [`RoomPreset::all`] (the designer's `preset` key).
    pub fn index(&self) -> usize {
        Self::all().iter().position(|p| p == self).unwrap_or(0)
    }

    /// The room type a room's name says (8 languages), else by its size:
    /// an office (open over 40 m²), corridor, restroom, meeting room,
    /// storage, classroom, workshop, shop, garage.
    /// [`RoomPreset::guess`], and when the name says nothing, the fixtures
    /// found in the room ("hob", "sink", "worktop" → kitchen; "bathtub",
    /// "shower", "toilet", "washbasin" → restroom).
    pub fn guess_with(name: &str, area: f64, fixtures: &[&str]) -> Self {
        let by_name = Self::guess(name, area);
        let says_nothing = matches!(by_name, Self::PrivateOffice | Self::OpenOffice)
            && !name.to_lowercase().contains("büro")
            && !name.to_lowercase().contains("office");
        if says_nothing {
            if fixtures
                .iter()
                .any(|k| matches!(*k, "hob" | "sink" | "worktop"))
            {
                return Self::Kitchen;
            }
            if fixtures
                .iter()
                .any(|k| matches!(*k, "bathtub" | "shower" | "toilet" | "washbasin"))
            {
                return Self::Restroom;
            }
        }
        by_name
    }

    pub fn guess(name: &str, area: f64) -> Self {
        let n = name.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
        if has(&[
            "flur",
            "gang",
            "corridor",
            "hallway",
            "couloir",
            "pasillo",
            "corridoio",
            "corredor",
            "коридор",
            "走廊",
            "过道",
            "diele",
            "foyer",
            "lobby",
            "vestibül",
            "windfang",
            // stairs: circulation too
            "treppe",
            "steigung",
            "stair",
            "escalier",
            "escalera",
            "scala",
            "escada",
            "лестниц",
            "楼梯",
        ]) {
            Self::Corridor
        } else if has(&[
            "wc",
            "toilet",
            "toilette",
            "sanitär",
            "bad",
            "dusch",
            "restroom",
            "aseo",
            "baño",
            "bagno",
            "banheiro",
            "туалет",
            "卫生间",
            "厕所",
            "lavabo",
        ]) {
            Self::Restroom
        } else if has(&[
            "besprech",
            "konferenz",
            "meeting",
            "conference",
            "réunion",
            "reunión",
            "riunion",
            "reunião",
            "переговор",
            "会议",
        ]) {
            Self::ConferenceRoom
        } else if has(&[
            "lager",
            "abstell",
            "storage",
            "store room",
            "archiv",
            "stock",
            "almacén",
            "magazzino",
            "depósito",
            "склад",
            "仓库",
            "储藏",
            "technik",
            // cellars of a house: storage
            "keller",
            "cellar",
            "basement",
            "sótano",
            "cantina",
            "porão",
            "подвал",
            "地下室",
        ]) {
            Self::Warehouse
        } else if has(&[
            "klasse",
            "unterricht",
            "classroom",
            "salle de classe",
            "aula",
            "sala de aula",
            "класс",
            "教室",
        ]) {
            Self::Classroom
        } else if has(&[
            "werkstatt",
            "workshop",
            "atelier",
            "taller",
            "officina",
            "oficina mecânica",
            "мастерск",
            "车间",
        ]) {
            Self::Workshop
        } else if has(&[
            "verkauf",
            "laden",
            "shop",
            "retail",
            "boutique",
            "tienda",
            "negozio",
            "loja",
            "магазин",
            "商店",
            "店",
        ]) {
            Self::Retail
        } else if has(&[
            "garage",
            "tiefgarage",
            "parking",
            "parkhaus",
            "aparcamiento",
            "parcheggio",
            "estacionamento",
            "парков",
            "车库",
            "停车",
        ]) {
            Self::ParkingGarage
        } else if has(&[
            "schlaf",
            "kinderzimmer",
            "gästezimmer",
            "gastzimmer",
            "bedroom",
            "bed room",
            "chambre",
            "dormitorio",
            "camera da letto",
            "quarto",
            "спальн",
            "卧室",
        ]) {
            Self::Bedroom
        } else if has(&[
            "küche",
            "kueche",
            "kuche",
            "kochnische",
            "kitchen",
            "cuisine",
            "cocina",
            "cucina",
            "cozinha",
            "кухн",
            "厨房",
        ]) {
            Self::Kitchen
        } else if has(&[
            "wohn",
            "living",
            "lounge",
            "séjour",
            "sejour",
            "salon",
            "sala de estar",
            "soggiorno",
            "гостин",
            "客厅",
            "起居",
        ]) {
            Self::LivingRoom
        } else if has(&[
            "großraum",
            "grossraum",
            "open office",
            "open-plan",
            "open plan",
            "open space",
            "plateau",
        ]) || area > 40.0
        {
            Self::OpenOffice
        } else {
            Self::PrivateOffice
        }
    }
}

impl RoomParams {
    /// Defaults of a room type (the designer's starting values).
    pub fn of_preset(preset: RoomPreset) -> Self {
        let room = preset.to_room();
        let refl = ReflectancePreset::Standard;
        Self {
            preset,
            length: room.length,
            width: room.width,
            height: room.height,
            workplane: room.workplane_height,
            suspension: room.suspension_length,
            target: preset.target_lux(),
            reflectance_preset: refl,
            reflectances: refl.to_reflectances(),
            llf_preset: LlfPreset::Led,
            maintenance: None,
            mode: SolveMode::TargetToCount,
            count: 12,
            lpd: 10.0,
            shape: None,
            fixed: None,
            moves: None,
            rest: Vec::new(),
        }
    }

    /// From a link query (with or without "#interior?"); missing keys take
    /// the preset's values, as the designer does.
    pub fn from_query(query: &str) -> Self {
        let q = query
            .trim_start_matches('#')
            .trim_start_matches("interior")
            .trim_start_matches('?');
        let kv: Vec<(String, String)> = q
            .split('&')
            .filter_map(|p| p.split_once('='))
            .map(|(k, v)| (k.to_string(), decode(v)))
            .collect();
        let get = |k: &str| kv.iter().find(|p| p.0 == k).map(|p| p.1.as_str());
        let num = |k: &str| {
            get(k)
                .and_then(|v| v.parse::<f64>().ok())
                .filter(|v| v.is_finite())
        };
        let preset = get("preset")
            .and_then(|v| v.parse::<usize>().ok())
            .and_then(|i| RoomPreset::all().get(i).copied())
            .unwrap_or(RoomPreset::Classroom);
        let mut p = Self::of_preset(preset);
        p.length = num("l").unwrap_or(p.length);
        p.width = num("w").unwrap_or(p.width);
        p.height = num("h").unwrap_or(p.height);
        p.workplane = num("wp").unwrap_or(p.workplane);
        p.suspension = num("sus").unwrap_or(p.suspension);
        p.target = num("target").unwrap_or(p.target);
        p.reflectance_preset = get("refl")
            .and_then(|v| v.parse::<usize>().ok())
            .and_then(|i| ReflectancePreset::all().get(i).copied())
            .unwrap_or(ReflectancePreset::Standard);
        let d = p.reflectance_preset.to_reflectances();
        p.reflectances = Reflectances::new(
            num("rc").map_or(d.ceiling, |v| v / 100.0),
            num("rw").map_or(d.wall, |v| v / 100.0),
            num("rf").map_or(d.floor, |v| v / 100.0),
        );
        p.llf_preset = get("llf")
            .and_then(|v| v.parse::<usize>().ok())
            .and_then(|i| LlfPreset::all().get(i).copied())
            .unwrap_or(LlfPreset::Led);
        p.maintenance = num("mf")
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(MAINTENANCE_MIN, 1.0));
        p.mode = match get("mode") {
            Some("count") => SolveMode::CountToIlluminance,
            Some("lpd") => SolveMode::TargetToLpd,
            _ => SolveMode::TargetToCount,
        };
        p.count = get("count").and_then(|v| v.parse().ok()).unwrap_or(12);
        p.lpd = num("lpd").unwrap_or(10.0);
        p.shape = get("shape").map(|v| pairs(v, ',')).filter(|v| v.len() >= 3);
        p.fixed = get("lfix").map(|v| pairs(v, ':')).filter(|v| !v.is_empty());
        p.moves = get("lmove").and_then(|v| {
            let (key, items) = v.split_once('~')?;
            let list: Vec<(usize, f64, f64)> = items
                .split(',')
                .filter_map(|it| {
                    let mut s = it.split(':');
                    Some((
                        s.next()?.parse().ok()?,
                        s.next()?.parse().ok()?,
                        s.next()?.parse().ok()?,
                    ))
                })
                .collect();
            (!list.is_empty()).then(|| (key.to_string(), list))
        });
        p.rest = kv
            .into_iter()
            .filter(|(k, _)| !OWN_KEYS.contains(&k.as_str()))
            .collect();
        p
    }

    /// The link query (without "#interior?"), the designer's key order.
    pub fn to_query(&self) -> String {
        let mut parts = vec![
            format!("preset={}", self.preset.index()),
            format!("l={:.2}", self.length),
            format!("w={:.2}", self.width),
            format!("h={:.2}", self.height),
            format!("wp={:.2}", self.workplane),
            format!("sus={:.2}", self.suspension),
            format!("target={:.0}", self.target),
            format!(
                "refl={}",
                ReflectancePreset::all()
                    .iter()
                    .position(|r| *r == self.reflectance_preset)
                    .unwrap_or(0)
            ),
            format!("rc={:.0}", self.reflectances.ceiling * 100.0),
            format!("rw={:.0}", self.reflectances.wall * 100.0),
            format!("rf={:.0}", self.reflectances.floor * 100.0),
            format!(
                "llf={}",
                LlfPreset::all()
                    .iter()
                    .position(|r| *r == self.llf_preset)
                    .unwrap_or(0)
            ),
        ];
        if let Some(mf) = self.maintenance {
            parts.push(format!("mf={mf:.3}"));
        }
        parts.push(
            match self.mode {
                SolveMode::TargetToCount => "mode=target",
                SolveMode::CountToIlluminance => "mode=count",
                SolveMode::TargetToLpd => "mode=lpd",
            }
            .to_string(),
        );
        if self.mode == SolveMode::CountToIlluminance {
            parts.push(format!("count={}", self.count));
        }
        if self.mode == SolveMode::TargetToLpd {
            parts.push(format!("lpd={:.1}", self.lpd));
        }
        for (k, v) in &self.rest {
            parts.push(format!("{k}={}", encode(v)));
        }
        if let Some((key, list)) = &self.moves {
            let items: Vec<String> = list
                .iter()
                .map(|(i, x, y)| format!("{i}:{x:.2}:{y:.2}"))
                .collect();
            parts.push(format!("lmove={key}~{}", items.join(",")));
        }
        if let Some(s) = &self.shape {
            let v: Vec<String> = s.iter().map(|(u, v)| format!("{u:.4},{v:.4}")).collect();
            parts.push(format!("shape={}", v.join(";")));
        }
        if let Some(f) = &self.fixed {
            let v: Vec<String> = f.iter().map(|(x, y)| format!("{x:.2}:{y:.2}")).collect();
            parts.push(format!("lfix={}", v.join(";")));
        }
        parts.join("&")
    }

    /// The outline in metres (the shape scaled to the bounds).
    pub fn shape_m(&self) -> Option<Vec<(f64, f64)>> {
        self.shape.as_ref().map(|s| {
            s.iter()
                .map(|&(u, v)| (u * self.length, v * self.width))
                .collect()
        })
    }

    pub fn room(&self) -> Room {
        Room::new(
            self.length,
            self.width,
            self.height,
            self.workplane,
            self.suspension,
        )
        .with_outline(self.shape_m())
    }

    /// The loss factors: the preset's, or the maintenance factor of one's
    /// own as one factor (the others 1).
    pub fn llf(&self) -> LightLossFactor {
        match self.maintenance {
            Some(mf) => LightLossFactor::new(mf.clamp(MAINTENANCE_MIN, 1.0), 1.0, 1.0, 1.0),
            None => self.llf_preset.to_llf(),
        }
    }

    /// Keeps `llf` in the link: nothing more when it is the preset's, else
    /// its product as the maintenance factor of one's own.
    pub fn set_llf(&mut self, llf: &LightLossFactor) {
        let preset = self.llf_preset.to_llf().total();
        let total = llf.total();
        self.maintenance =
            ((total - preset).abs() > 5e-4).then(|| total.clamp(MAINTENANCE_MIN, 1.0));
    }

    /// The design with this luminaire: the count, layout and illuminance,
    /// and (with `ppb`) the point-by-point grid for uniformity.
    pub fn compute(&self, ldt: &Eulumdat, cu: &CuTable, ppb: bool) -> ZonalResult {
        design_room(
            ldt,
            &self.room(),
            &self.reflectances,
            &self.llf(),
            self.target,
            cu,
            self.mode,
            self.count,
            self.lpd,
            self.fixed.as_deref(),
            self.moves.as_ref().map(|(k, l)| (k.as_str(), l.as_slice())),
            ppb,
        )
    }
}

/// One room's design: the zonal count and layout, the building model's
/// positions (`fixed`) or the hand moves of the layout they were made in,
/// and with `ppb` the point-by-point overlay (30 cells). The Interior
/// designer and the floor use this, so both give the same numbers.
#[allow(clippy::too_many_arguments)]
pub fn design_room(
    ldt: &Eulumdat,
    room: &Room,
    reflectances: &Reflectances,
    llf: &LightLossFactor,
    target: f64,
    cu: &CuTable,
    mode: SolveMode,
    count: usize,
    lpd: f64,
    fixed: Option<&[(f64, f64)]>,
    moves: Option<(&str, &[HandMove])>,
    ppb: bool,
) -> ZonalResult {
    let mut zr = compute_zonal(
        ldt,
        room,
        reflectances,
        llf,
        target,
        cu,
        mode,
        Some(count),
        Some(lpd),
    );
    if let Some(pos) = fixed {
        zr = zr.with_positions(pos, room.area());
    }
    let key = layout_key(&zr.layout);
    let hand: Vec<(usize, f64, f64)> = match moves {
        Some((k, list)) if k == key => list
            .iter()
            .map(|&(i, x, y)| (i, x.clamp(0.0, room.length), y.clamp(0.0, room.width)))
            .collect(),
        _ => Vec::new(),
    };
    if fixed.is_some() {
        for (i, x, y) in hand {
            if let Some(m) = zr.layout.moved.get_mut(i) {
                *m = (i, x, y);
            }
        }
    } else {
        zr.layout.moved = hand;
    }
    if ppb && zr.layout.count > 0 {
        zr.ppb = Some(compute_ppb_overlay(
            ldt,
            &zr.layout,
            room,
            30,
            zr.llf_total,
            zr.cu,
            zr.achieved_illuminance,
        ));
    }
    zr
}

/// A room of a floor.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FloorRoom {
    pub id: String,
    pub name: String,
    /// Corners in floor metres (x east, y south).
    pub outline: Vec<(f64, f64)>,
    /// Project item id of the luminaire lighting it (`None`: the one loaded).
    #[cfg_attr(feature = "serde", serde(default))]
    pub luminaire: Option<String>,
    /// The room's design: the Interior designer's query.
    pub design: String,
    /// What stands in the room, as recognised on the plan (bathtub,
    /// shower, toilet, washbasin, hob, sink, worktop, appliance).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub fixtures: Vec<FloorFixture>,
}

/// A fixture of a room: its kind ("bathtub", "shower", "toilet",
/// "washbasin", "hob", "sink", "worktop", "appliance") and outline (floor m).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FloorFixture {
    pub kind: String,
    pub outline: Vec<(f64, f64)>,
}

fn bounds(p: &[(f64, f64)]) -> (f64, f64, f64, f64) {
    p.iter()
        .fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |b, q| {
            (b.0.min(q.0), b.1.min(q.1), b.2.max(q.0), b.3.max(q.1))
        })
}

fn polygon_area(p: &[(f64, f64)]) -> f64 {
    let n = p.len();
    (0..n)
        .map(|i| p[i].0 * p[(i + 1) % n].1 - p[(i + 1) % n].0 * p[i].1)
        .sum::<f64>()
        .abs()
        / 2.0
}

/// An axis-aligned rectangle filling its bounds (no shape needed).
fn is_rectangle(p: &[(f64, f64)]) -> bool {
    let (x0, y0, x1, y1) = bounds(p);
    p.len() == 4
        && p.iter().all(|&(x, y)| {
            ((x - x0).abs() < 0.005 || (x - x1).abs() < 0.005)
                && ((y - y0).abs() < 0.005 || (y - y1).abs() < 0.005)
        })
}

impl FloorRoom {
    /// A room found on a plan: its type guessed from the name and size,
    /// the type's defaults, the given height, the outline's bounds.
    pub fn new(id: &str, name: &str, outline: Vec<(f64, f64)>, height: f64) -> Self {
        Self::with_fixtures(id, name, outline, height, Vec::new())
    }

    /// [`FloorRoom::new`] with the fixtures found in it (they help tell
    /// the type: a hob makes a kitchen, a bathtub a bathroom).
    pub fn with_fixtures(
        id: &str,
        name: &str,
        outline: Vec<(f64, f64)>,
        height: f64,
        fixtures: Vec<FloorFixture>,
    ) -> Self {
        let kinds: Vec<&str> = fixtures.iter().map(|f| f.kind.as_str()).collect();
        let preset = RoomPreset::guess_with(name, polygon_area(&outline), &kinds);
        let mut p = RoomParams::of_preset(preset);
        p.height = height;
        p.suspension = p.suspension.min((height - p.workplane - 0.5).max(0.0));
        let mut r = Self {
            id: id.to_string(),
            name: name.to_string(),
            outline: Vec::new(),
            luminaire: None,
            design: String::new(),
            fixtures,
        };
        r.set_outline(outline, p);
        r
    }

    /// The north-west corner of the outline's bounds, in floor metres:
    /// where the room's own frame (0..length × 0..width) starts.
    pub fn origin(&self) -> (f64, f64) {
        let b = bounds(&self.outline);
        (b.0, b.1)
    }

    pub fn area(&self) -> f64 {
        polygon_area(&self.outline)
    }

    pub fn params(&self) -> RoomParams {
        RoomParams::from_query(&self.design)
    }

    /// A new outline (floor metres) into the design: length and width from
    /// its bounds, the shape relative to them (none for a rectangle).
    pub fn set_outline(&mut self, outline: Vec<(f64, f64)>, mut p: RoomParams) {
        let (x0, y0, x1, y1) = bounds(&outline);
        let (l, w) = ((x1 - x0).max(0.1), (y1 - y0).max(0.1));
        p.length = l;
        p.width = w;
        p.shape = (!is_rectangle(&outline)).then(|| {
            outline
                .iter()
                .map(|&(x, y)| ((x - x0) / l, (y - y0) / w))
                .collect()
        });
        self.design = p.to_query();
        self.outline = outline;
    }

    /// The designer changed the room (its length, width or drawn outline):
    /// the outline follows, from the same north-west corner.
    pub fn set_design(&mut self, query: &str) {
        let (x0, y0) = self.origin();
        let p = RoomParams::from_query(query);
        self.outline = match p.shape_m() {
            Some(s) => s.iter().map(|&(x, y)| (x0 + x, y0 + y)).collect(),
            None => vec![
                (x0, y0),
                (x0 + p.length, y0),
                (x0 + p.length, y0 + p.width),
                (x0, y0 + p.width),
            ],
        };
        self.design = query
            .trim_start_matches('#')
            .trim_start_matches("interior")
            .trim_start_matches('?')
            .to_string();
    }
}

/// Where a floor's plan comes from and how it lies on the floor.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FloorPlanRef {
    /// Project item id of the plan file.
    pub document: String,
    /// "dxf", "pdf", "svg", "picture" or "ifc".
    pub kind: String,
    #[cfg_attr(feature = "serde", serde(default))]
    pub page: usize,
    pub metres_per_unit: f64,
    pub rotation_deg: f64,
    pub offset: (f64, f64),
    /// Where the scale came from: "units:mm", "note:100", "assumed:mm",
    /// "points", "unknown".
    #[cfg_attr(feature = "serde", serde(default))]
    pub scale_from: String,
    /// Layers shown differently from their default (by name).
    #[cfg_attr(feature = "serde", serde(default))]
    pub hidden_layers: Vec<String>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub shown_layers: Vec<String>,
    #[cfg_attr(feature = "serde", serde(default = "default_gaps"))]
    pub close_gaps: f64,
    #[cfg_attr(feature = "serde", serde(default = "default_opacity"))]
    pub opacity: f64,
    /// Texts read from a picture by text recognition (kept, so the plan
    /// opens again without it): room names, dimensions, levels.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub texts: Vec<PlanText>,
    /// A plan not to scale, stretched to its dimensions (replaces
    /// `metres_per_unit`; "dims-stretch:…" in `scale_from`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub stretch: Option<PlanStretch>,
}

/// A text read from a plan picture: its box in drawing units (pixels).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PlanText {
    pub text: String,
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    /// 0 upright, 90 read bottom to top, −90 top to bottom.
    #[cfg_attr(feature = "serde", serde(default))]
    pub turn: i32,
}

/// Drawing units → metres along x and y separately: knots (units, metres)
/// and the scale beyond them.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PlanStretch {
    pub x: Vec<(f64, f64)>,
    pub x_scale: f64,
    pub y: Vec<(f64, f64)>,
    pub y_scale: f64,
}

#[cfg(feature = "serde")]
fn default_gaps() -> f64 {
    2.5
}
#[cfg(feature = "serde")]
fn default_opacity() -> f64 {
    0.6
}

/// A floor: its plan and its rooms.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FloorDesign {
    pub version: u32,
    pub id: String,
    pub name: String,
    #[cfg_attr(feature = "serde", serde(default))]
    pub plan: Option<FloorPlanRef>,
    /// Ceiling height new rooms get (m).
    #[cfg_attr(feature = "serde", serde(default = "default_height"))]
    pub height: f64,
    #[cfg_attr(feature = "serde", serde(default))]
    pub rooms: Vec<FloorRoom>,
    /// Doors known besides those on the escape routes (from a building
    /// model): their centres (m).
    #[cfg_attr(feature = "serde", serde(default))]
    pub doors: Vec<(f64, f64)>,
    /// Emergency lighting of the whole floor.
    #[cfg_attr(feature = "serde", serde(default))]
    pub emergency: Option<FloorEmergency>,
}

#[cfg(feature = "serde")]
fn default_height() -> f64 {
    2.8
}

/// Emergency lighting of a whole floor: its escape routes (through the
/// rooms), points of emphasis, the luminaire, the profile.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FloorEmergency {
    /// Profile id (`Limits::by_id`).
    #[cfg_attr(feature = "serde", serde(default = "default_standard"))]
    pub standard: String,
    #[cfg_attr(feature = "serde", serde(default))]
    pub routes: Vec<EscapeRoute>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub points: Vec<EmphasisPoint>,
    /// "route" / "open" (the demo optics), "loaded", or a project item id.
    #[cfg_attr(feature = "serde", serde(default = "default_em_luminaire"))]
    pub luminaire: String,
    /// Emergency flux (lm); `None`: the luminaire's own.
    #[cfg_attr(feature = "serde", serde(default))]
    pub flux_lm: Option<f64>,
    /// Mounting height (m); `None`: the floor's height.
    #[cfg_attr(feature = "serde", serde(default))]
    pub height: Option<f64>,
    #[cfg_attr(feature = "serde", serde(default = "default_mf"))]
    pub maintenance_factor: f64,
    /// Width of the openings cut where routes cross walls (m).
    #[cfg_attr(feature = "serde", serde(default = "default_door"))]
    pub door_width: f64,
}

#[cfg(feature = "serde")]
fn default_standard() -> String {
    "en1838".into()
}
#[cfg(feature = "serde")]
fn default_em_luminaire() -> String {
    "route".into()
}
#[cfg(feature = "serde")]
fn default_mf() -> f64 {
    0.8
}
#[cfg(feature = "serde")]
fn default_door() -> f64 {
    1.0
}

impl FloorEmergency {
    pub fn new(standard: &str) -> Self {
        Self {
            standard: standard.to_string(),
            routes: Vec::new(),
            points: Vec::new(),
            luminaire: "route".into(),
            flux_lm: None,
            height: None,
            maintenance_factor: 0.8,
            door_width: 1.0,
        }
    }
}

impl FloorDesign {
    pub fn new(id: &str, name: &str) -> Self {
        Self {
            version: 1,
            id: id.to_string(),
            name: name.to_string(),
            plan: None,
            height: 2.8,
            rooms: Vec::new(),
            doors: Vec::new(),
            emergency: None,
        }
    }

    /// The rooms for emergency lighting: circulation (corridors, stairs)
    /// carries routes, not open areas; meeting rooms, classrooms, shops and
    /// open offices are crowded places, other rooms other places.
    pub fn emergency_areas(&self) -> Vec<FloorArea> {
        self.rooms
            .iter()
            .map(|r| FloorArea {
                name: r.name.clone(),
                polygon: r.outline.clone(),
                open: match r.params().preset {
                    RoomPreset::Corridor => None,
                    RoomPreset::OpenOffice
                    | RoomPreset::ConferenceRoom
                    | RoomPreset::Classroom
                    | RoomPreset::Retail => Some(PlaceCategory::CrowdedPlace),
                    _ => Some(PlaceCategory::OtherPlace),
                },
            })
            .collect()
    }

    /// The walls (the rooms' outlines) with the doors cut into them: where
    /// the escape routes cross them, at the known doors and at the exits.
    pub fn walls_and_doors(&self) -> (Vec<Wall>, Vec<Door>) {
        let polys: Vec<Vec<(f64, f64)>> = self.rooms.iter().map(|r| r.outline.clone()).collect();
        let (routes, width) = self
            .emergency
            .as_ref()
            .map(|e| (e.routes.as_slice(), e.door_width))
            .unwrap_or((&[], 1.0));
        walls_and_doors(&polys, routes, width, &self.door_points())
    }

    /// Doors that are not on a route: the known ones (from a building
    /// model), then the exits of the emergency plan, each with `true` for
    /// an exit.
    pub fn known_doors(&self) -> Vec<((f64, f64), bool)> {
        let mut out: Vec<((f64, f64), bool)> = self.doors.iter().map(|&c| (c, false)).collect();
        if let Some(e) = &self.emergency {
            for p in e
                .points
                .iter()
                .filter(|p| p.kind == crate::emergency::EmphasisKind::Exit)
            {
                match out
                    .iter_mut()
                    .find(|(c, _)| (c.0 - p.x).hypot(c.1 - p.y) < 0.8)
                {
                    Some(d) => d.1 = true,
                    None => out.push(((p.x, p.y), true)),
                }
            }
        }
        out
    }

    /// The centres of [`Self::known_doors`].
    pub fn door_points(&self) -> Vec<(f64, f64)> {
        self.known_doors().into_iter().map(|(c, _)| c).collect()
    }

    /// A new room id ("r1", "r2", …).
    pub fn next_room_id(&self) -> String {
        let n = self
            .rooms
            .iter()
            .filter_map(|r| r.id.strip_prefix('r').and_then(|v| v.parse::<usize>().ok()))
            .max()
            .unwrap_or(0);
        format!("r{}", n + 1)
    }
}

/// One room's numbers for the floor's table.
#[derive(Debug, Clone, PartialEq)]
pub struct RoomSummary {
    pub area: f64,
    pub target: f64,
    pub achieved: f64,
    /// Emin / Eavg of the point-by-point grid, when computed.
    pub uniformity: Option<f64>,
    pub count: usize,
    pub watts: f64,
    pub lumens: f64,
}

impl RoomSummary {
    pub fn of(p: &RoomParams, zr: &ZonalResult) -> Self {
        Self {
            area: p.room().area(),
            target: p.target,
            achieved: zr.achieved_illuminance,
            uniformity: zr.ppb.as_ref().map(|b| b.uniformity_min_avg),
            count: zr.layout.count,
            watts: zr.luminaire_watts * zr.layout.count as f64,
            lumens: zr.luminaire_lumens * zr.layout.count as f64,
        }
    }

    /// The target is met (within 1 %).
    pub fn meets(&self) -> bool {
        self.achieved >= 0.99 * self.target
    }

    pub fn lpd(&self) -> f64 {
        if self.area > 0.0 {
            self.watts / self.area
        } else {
            0.0
        }
    }
}

/// The floor's totals: area, luminaires, power, power per m², rooms below
/// their target.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FloorTotals {
    pub rooms: usize,
    pub area: f64,
    pub count: usize,
    pub watts: f64,
    pub below_target: usize,
}

impl FloorTotals {
    pub fn of(rooms: &[RoomSummary]) -> Self {
        rooms.iter().fold(Self::default(), |t, r| Self {
            rooms: t.rooms + 1,
            area: t.area + r.area,
            count: t.count + r.count,
            watts: t.watts + r.watts,
            below_target: t.below_target + usize::from(!r.meets()),
        })
    }

    pub fn lpd(&self) -> f64 {
        if self.area > 0.0 {
            self.watts / self.area
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_round_trip_keeps_other_keys() {
        let q = "preset=2&l=10.0&w=8.0&h=3.0&wp=0.80&sus=0.00&target=500&refl=0&rc=70&rw=50&rf=20&llf=0&mode=count&count=9&view=3d&sensor=demo0&splace=auto&lmove=3x3:9~0:2.61:2.14,4:5.00:4.00&shape=0.000,0.000;1.000,0.000;1.000,0.500;0.500,0.500;0.500,1.000;0.000,1.000&emr=19.5,3.75;5,3.75~2";
        let p = RoomParams::from_query(q);
        assert_eq!(p.preset, RoomPreset::Classroom);
        assert_eq!((p.length, p.width, p.count), (10.0, 8.0, 9));
        assert_eq!(p.mode, SolveMode::CountToIlluminance);
        assert_eq!(p.shape.as_ref().unwrap().len(), 6);
        assert_eq!(p.moves.as_ref().unwrap().1.len(), 2);
        assert_eq!(
            p.rest,
            vec![
                ("view".into(), "3d".into()),
                ("sensor".into(), "demo0".into()),
                ("splace".into(), "auto".into()),
                ("emr".into(), "19.5,3.75;5,3.75~2".into())
            ]
        );
        let back = RoomParams::from_query(&p.to_query());
        assert_eq!(back, p);
        // defaults of the preset for missing keys
        let d = RoomParams::from_query("#interior?preset=3");
        assert_eq!(
            (d.preset, d.target, d.width),
            (RoomPreset::Corridor, 100.0, 2.0)
        );
    }

    #[test]
    fn room_types_from_names() {
        for (n, a, p) in [
            ("Büro 1.01", 21.0, RoomPreset::PrivateOffice),
            ("Großraum 1.10", 106.0, RoomPreset::OpenOffice),
            ("Office", 80.0, RoomPreset::OpenOffice),
            ("Flur 1.00", 56.0, RoomPreset::Corridor),
            ("WC Damen", 12.0, RoomPreset::Restroom),
            ("Besprechung 1.04", 37.0, RoomPreset::ConferenceRoom),
            ("Lager", 17.0, RoomPreset::Warehouse),
            ("Treppe 1.11", 11.8, RoomPreset::Corridor),
            ("会议室", 30.0, RoomPreset::ConferenceRoom),
            ("Salle de classe 3", 60.0, RoomPreset::Classroom),
            // homes
            ("Wohnen (5)", 32.0, RoomPreset::LivingRoom),
            ("Wohnzimmer", 45.0, RoomPreset::LivingRoom),
            ("Living room", 25.0, RoomPreset::LivingRoom),
            ("客厅", 25.0, RoomPreset::LivingRoom),
            ("Schlafzimmer (4)", 15.0, RoomPreset::Bedroom),
            ("Kinderzimmer", 12.0, RoomPreset::Bedroom),
            ("Bedroom 2", 12.0, RoomPreset::Bedroom),
            ("Chambre", 12.0, RoomPreset::Bedroom),
            ("Bad (3)", 8.0, RoomPreset::Restroom),
            ("Keller 1", 10.7, RoomPreset::Warehouse),
            ("küche", 10.8, RoomPreset::Kitchen),
            ("Wohnküche", 25.0, RoomPreset::Kitchen),
            ("Kitchen", 9.0, RoomPreset::Kitchen),
            ("Bad/WC", 7.9, RoomPreset::Restroom),
        ] {
            assert_eq!(RoomPreset::guess(n, a), p, "{n}");
        }
    }

    #[test]
    fn floor_room_frames() {
        let l = vec![
            (12.06, 7.6),
            (27.3, 7.6),
            (27.3, 10.6),
            (31.7, 10.6),
            (31.7, 13.7),
            (12.06, 13.7),
        ];
        let mut r = FloorRoom::new("r1", "Großraum 1.10", l.clone(), 2.9);
        assert!((r.area() - 106.604).abs() < 1e-6);
        let p = r.params();
        assert_eq!(p.preset, RoomPreset::OpenOffice);
        assert!(
            (p.length - 19.64).abs() < 0.006
                && (p.width - 6.1).abs() < 0.006
                && (p.height - 2.9).abs() < 1e-9
        );
        assert_eq!(p.shape.as_ref().unwrap().len(), 6);
        assert!((p.room().area() - 106.604).abs() < 0.05);
        // the designer stretches it: the outline follows from its corner
        let mut q = p.clone();
        q.length = 20.0;
        r.set_design(&q.to_query());
        let (x0, y0) = r.origin();
        assert!((x0 - 12.06).abs() < 1e-9 && (y0 - 7.6).abs() < 1e-9);
        assert!(r.outline.iter().any(|p| (p.0 - 32.06).abs() < 1e-3));
        // a rectangle needs no shape
        let rect = FloorRoom::new(
            "r2",
            "Büro 1.01",
            vec![(0.3, 0.3), (4.44, 0.3), (4.44, 5.4), (0.3, 5.4)],
            2.8,
        );
        assert!(rect.params().shape.is_none());
        assert_eq!(rect.origin(), (0.3, 0.3));
    }
}
