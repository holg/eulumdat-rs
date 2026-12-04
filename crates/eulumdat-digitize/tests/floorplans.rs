//! Floor plans → rooms, on our synthetic office floor (tests/fixtures/
//! floorplan, made by make_floor.py): the same floor as DXF in mm, turned
//! by 17° in metres, vector PDF at 1:100, SVG, a 100 dpi picture and that
//! picture as a scanned PDF. `floor_rooms.json` holds each room's name,
//! polygon and area.
#![cfg(feature = "plan")]

use eulumdat_digitize::floorplan::rooms::{FindSettings, RoomError, RoomFinder, RoomOutline};
use eulumdat_digitize::floorplan::{Drawing, Placement, ScaleSource};

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/floorplan");

/// (name, area, polygon) of the oracle (its JSON read by hand: no serde here).
type Oracle = Vec<(String, f64, Vec<(f64, f64)>)>;

fn oracle() -> Oracle {
    let text = std::fs::read_to_string(format!("{DIR}/floor_rooms.json")).unwrap();
    let mut out = Vec::new();
    for part in text.split("\"name\": ").skip(1) {
        let name = part[1..].split('"').next().unwrap().to_string();
        let poly_txt = part
            .split("\"polygon\": ")
            .nth(1)
            .unwrap()
            .split("\"area\"")
            .next()
            .unwrap();
        let nums: Vec<f64> = poly_txt
            .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
            .filter_map(|s| s.parse().ok())
            .collect();
        let poly = nums
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| (p[0], p[1]))
            .collect();
        let area: f64 = part
            .split("\"area\": ")
            .nth(1)
            .unwrap()
            .split(|c: char| c == '}' || c == ',' || c.is_whitespace())
            .next()
            .unwrap()
            .parse()
            .unwrap();
        out.push((name, area, poly));
    }
    out
}

fn rooms(
    d: &Drawing,
    scale: Option<f64>,
    f: impl Fn(&mut FindSettings),
) -> (Vec<RoomOutline>, f64, Placement) {
    let hidden = d.default_hidden();
    let (hint, _) = d.scale_hint(&hidden);
    let angle = d.dominant_angle(&hidden).unwrap_or(0.0);
    let pl = Placement::fit(d, &hidden, scale.or(hint).unwrap(), -angle);
    let mut s = FindSettings::new(hidden);
    f(&mut s);
    let rf = RoomFinder::new(d, &pl, &s).unwrap();
    (rf.all_rooms(), angle, pl)
}

/// Every oracle room by name (all but `except`), area within `tol`, the
/// corner count of the drawing.
fn by_name(found: &[RoomOutline], tol: f64, except: &[&str]) {
    for (name, area, poly) in oracle() {
        if except.contains(&name.as_str()) {
            continue;
        }
        let r = found
            .iter()
            .find(|r| r.name.as_deref() == Some(name.as_str()))
            .unwrap_or_else(|| {
                panic!(
                    "{name} not found in {:?}",
                    found.iter().map(|r| &r.name).collect::<Vec<_>>()
                )
            });
        assert!(
            (r.area - area).abs() <= tol * area,
            "{name}: {} m² for {area}",
            r.area
        );
        assert_eq!(r.polygon.len(), poly.len(), "{name}: {:?}", r.polygon);
        assert!(r.area_mismatch().is_none(), "{name}");
        assert_eq!(
            r.stated_area,
            Some((area * 100.0).round() / 100.0),
            "{name}"
        );
    }
}

#[test]
fn dxf_in_millimetres() {
    let d = Drawing::from_dxf(&std::fs::read(format!("{DIR}/floor_mm.dxf")).unwrap()).unwrap();
    let hidden = d.default_hidden();
    assert_eq!(
        d.scale_hint(&hidden),
        (Some(0.001), ScaleSource::Units("mm"))
    );
    let shown: Vec<&str> = d
        .layers
        .iter()
        .zip(&hidden)
        .filter(|(_, h)| !**h)
        .map(|(l, _)| l.name.as_str())
        .collect();
    assert_eq!(shown, ["A-WALL", "A-GLAZ"]);
    let (found, angle, pl) = rooms(&d, None, |_| {});
    assert!(angle.abs() < 1e-6);
    assert_eq!(found.len(), 12);
    by_name(&found, 0.002, &[]);
    // the building's north-west corner at 0, 0: rooms where the oracle has them
    let office = found
        .iter()
        .find(|r| r.name.as_deref() == Some("Büro 1.01"))
        .unwrap();
    assert!(
        office
            .polygon
            .iter()
            .any(|p| (p.0 - 0.3).abs() < 1e-6 && (p.1 - 0.3).abs() < 1e-6),
        "{:?}",
        office.polygon
    );
    assert!(pl.offset.1 > 13.9);
}

#[test]
fn dxf_turned_by_17_degrees_in_metres() {
    let d = Drawing::from_dxf(&std::fs::read(format!("{DIR}/floor_rot17.dxf")).unwrap()).unwrap();
    let (found, angle, _) = rooms(&d, None, |_| {});
    // DXF's y turned: the walls at −17° on a y-down page
    assert!((angle + 17.0).abs() < 0.01, "{angle}");
    assert_eq!(found.len(), 12);
    by_name(&found, 0.003, &[]);
    // turned straight: every edge on an axis
    for r in &found {
        for k in 0..r.polygon.len() {
            let (a, b) = (r.polygon[k], r.polygon[(k + 1) % r.polygon.len()]);
            let t = (b.1 - a.1).atan2(b.0 - a.0).to_degrees().rem_euclid(90.0);
            assert!(t.min(90.0 - t) < 0.05, "{:?}: edge at {t}°", r.name);
        }
    }
}

#[test]
fn vector_pdf_at_1_100() {
    let f = eulumdat_digitize::pdf::PdfFile::open(
        &std::fs::read(format!("{DIR}/floor_1-100.pdf")).unwrap(),
    )
    .unwrap();
    let d = Drawing::from_pdf_page(&f.page(0).unwrap());
    let hidden = d.default_hidden();
    let (scale, src) = d.scale_hint(&hidden);
    assert_eq!(src, ScaleSource::Note(100));
    assert!((scale.unwrap() - 25.4 / 72.0 * 0.1).abs() < 1e-9);
    // thin lines (doors, windows, desks, stairs, dimensions) hidden at first
    let shown: Vec<&str> = d
        .layers
        .iter()
        .zip(&hidden)
        .filter(|(_, h)| !**h)
        .map(|(l, _)| l.name.as_str())
        .collect();
    assert_eq!(shown, ["filled areas", "0.35 mm"]);
    let (found, _, _) = rooms(&d, None, |_| {});
    // the title block (the box with "M 1:100") is no room
    assert_eq!(
        found.len(),
        12,
        "{:?}",
        found.iter().map(|r| (&r.name, r.area)).collect::<Vec<_>>()
    );
    by_name(&found, 0.002, &[]);
}

#[test]
fn svg_sheet() {
    let d =
        Drawing::from_svg(&std::fs::read_to_string(format!("{DIR}/floor.svg")).unwrap()).unwrap();
    let hidden = d.default_hidden();
    assert_eq!(d.scale_hint(&hidden).1, ScaleSource::Note(100));
    let (found, _, pl) = rooms(&d, None, |_| {});
    // its step lines are on a shown layer, but the stair's stamp states its
    // area: the walls alone give it whole
    by_name(&found, 0.002, &[]);
    assert_eq!(
        found.len(),
        12,
        "{:?}",
        found.iter().map(|r| (&r.name, r.area)).collect::<Vec<_>>()
    );
    // one click into a step of it says so
    let rf = RoomFinder::new(&d, &pl, &FindSettings::new(hidden)).unwrap();
    let office = found
        .iter()
        .find(|r| r.name.as_deref() == Some("Büro 1.01"))
        .unwrap();
    let (cx, cy) = office
        .polygon
        .iter()
        .fold((0.0, 0.0), |a, p| (a.0 + p.0 / 4.0, a.1 + p.1 / 4.0));
    assert_eq!(
        rf.room_at((cx, cy)).unwrap().name.as_deref(),
        Some("Büro 1.01")
    );
}

/// Pictures: no names (no text); rooms found where the oracle has them
/// (the building's corner is 5 m, 6 m from the sheet's on paper at
/// 1:100), areas within 8 % (the door swings belong to the corridor there).
fn picture_rooms(found: &[RoomOutline]) {
    let mut matched = 0;
    for (name, area, poly) in oracle() {
        let (cx, cy) = poly.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0, a.1 + p.1));
        let n = poly.len() as f64;
        let mut at = (cx / n + 5.0, cy / n + 6.0);
        if name.starts_with("Großraum") {
            at = (19.0 + 5.0, 11.0 + 6.0);
        }
        if let Some(r) = found
            .iter()
            .find(|r| eulumdat_digitize::floorplan::rooms::inside(&r.polygon, at))
        {
            if name != "Flur 1.00" {
                assert!(
                    (r.area - area).abs() < 0.08 * area,
                    "{name}: {} m² for {area}",
                    r.area
                );
            }
            matched += 1;
        }
    }
    assert!(matched >= 11, "{matched} rooms of 12 found");
}

#[test]
fn picture_of_the_sheet() {
    let img = image::open(format!("{DIR}/floor_100dpi.png"))
        .unwrap()
        .to_rgb8();
    let d = Drawing::from_picture(img.as_raw(), img.width() as usize, img.height() as usize, 3);
    assert_eq!(d.scale_hint(&d.default_hidden()).1, ScaleSource::Unknown);
    // 100 dpi at 1:100: a pixel is 2.54 cm
    let (found, _, _) = rooms(&d, Some(0.0254), |_| {});
    picture_rooms(&found);
}

#[test]
fn scanned_pdf() {
    let f = eulumdat_digitize::pdf::PdfFile::open(
        &std::fs::read(format!("{DIR}/floor_scan.pdf")).unwrap(),
    )
    .unwrap();
    let items = f.page(0).unwrap();
    let mut d = Drawing::from_pdf_page(&items);
    assert!(d.segments.is_empty() && items.images.len() == 1);
    let im = &items.images[0];
    let eulumdat_digitize::pdf::ImageData::Jpeg(jpg) = &im.data else {
        panic!("a JPEG")
    };
    let pic = image::load_from_memory(jpg).unwrap().to_rgb8();
    d.add_picture(
        pic.as_raw(),
        pic.width() as usize,
        pic.height() as usize,
        3,
        (im.x0, im.y0, im.x1, im.y1),
    );
    // a point is 0.3528 mm on paper, 3.528 cm at 1:100
    let (found, _, _) = rooms(&d, Some(25.4 / 72.0 * 0.1), |_| {});
    picture_rooms(&found);
}

#[test]
fn open_rooms_are_reported() {
    // without the windows and without closing openings, the offices are
    // open to the outside
    let d = Drawing::from_dxf(&std::fs::read(format!("{DIR}/floor_mm.dxf")).unwrap()).unwrap();
    let mut hidden = d.default_hidden();
    let glaz = d.layers.iter().position(|l| l.name == "A-GLAZ").unwrap();
    hidden[glaz] = true;
    let pl = Placement::fit(&d, &d.default_hidden(), 0.001, 0.0);
    let mut s = FindSettings::new(hidden);
    s.close_gaps = 0.0;
    let rf = RoomFinder::new(&d, &pl, &s).unwrap();
    assert_eq!(rf.room_at((2.0, 2.0)).unwrap_err(), RoomError::Open);
    assert_eq!(rf.room_at((-50.0, 2.0)).unwrap_err(), RoomError::Outside);
    // the default closes the window openings along the wall
    let rf = RoomFinder::new(&d, &pl, &FindSettings::new(d.default_hidden())).unwrap();
    assert_eq!(
        rf.room_at((2.0, 2.0)).unwrap().name.as_deref(),
        Some("Büro 1.01")
    );
}

// ---------------------------------------------------------------------------
// A sketch not to scale (make_sketch.py): 90 px per metre across, 125 down.
// The written dimensions give the sizes; the hatched part and the band of
// dimension lines under the building are no rooms.

/// A read text: its words, box and turn.
type ReadText = (String, (f64, f64, f64, f64), i32);

/// The sketch's texts as text recognition gives them (box, turn).
fn sketch_texts() -> Vec<ReadText> {
    let text = std::fs::read_to_string(format!("{DIR}/sketch_texts.json")).unwrap();
    let texts = text.split("\"rooms\"").next().unwrap();
    texts
        .split("\"text\": \"")
        .skip(1)
        .map(|part| {
            let t = part.split('"').next().unwrap().to_string();
            let nums: Vec<f64> = part
                .split("\"box\": [")
                .nth(1)
                .unwrap()
                .split(']')
                .next()
                .unwrap()
                .split(',')
                .map(|n| n.trim().parse().unwrap())
                .collect();
            let turn: i32 = part
                .split("\"turn\": ")
                .nth(1)
                .unwrap()
                .split(|c: char| !(c.is_ascii_digit() || c == '-'))
                .next()
                .unwrap()
                .parse()
                .unwrap();
            (t, (nums[0], nums[1], nums[2], nums[3]), turn)
        })
        .collect()
}

fn sketch() -> Drawing {
    let img = image::open(format!("{DIR}/sketch_not_to_scale.png"))
        .unwrap()
        .to_rgb8();
    Drawing::from_picture(img.as_raw(), img.width() as usize, img.height() as usize, 3)
}

/// The rooms of a picture plan with read texts: its dimensions' scale or
/// stretch, their lines no walls.
fn rooms_by_dimensions(d: &Drawing) -> (Vec<RoomOutline>, RoomFinder) {
    use eulumdat_digitize::floorplan::dims::Fit;
    let hidden = d.default_hidden();
    let dims = d.dimensions();
    let scale = dims.scale.as_ref().expect("a scale from the dimensions");
    let pl = match &scale.fit {
        Fit::Uniform(m) => Placement::fit(d, &hidden, *m, 0.0),
        Fit::Stretched(st) => Placement::fit_with(d, &hidden, 1.0, 0.0, Some(st.clone())),
    };
    let mut s = FindSettings::new(hidden);
    s.ignore = dims.ignore.clone();
    let rf = RoomFinder::new(d, &pl, &s).unwrap();
    (rf.all_rooms(), rf)
}

fn check_sketch_rooms(found: &[RoomOutline]) {
    let names: Vec<_> = found.iter().map(|r| r.name.clone()).collect();
    assert_eq!(found.len(), 2, "{names:?}");
    for (name, area) in [("Hobby", 3.50 * 3.60), ("Vorrat", 2.80 * 3.60)] {
        let r = found
            .iter()
            .find(|r| r.name.as_deref() == Some(name))
            .unwrap_or_else(|| panic!("{name} not in {names:?}"));
        assert!(
            (r.area - area).abs() < 0.03 * area,
            "{name}: {:.2} m² for {area:.2}",
            r.area
        );
    }
}

#[test]
fn sketch_not_to_scale_sized_by_its_dimensions() {
    use eulumdat_digitize::floorplan::dims::Fit;
    let mut d = sketch();
    for (t, b, turn) in sketch_texts() {
        d.add_read_text(&t, b, turn);
    }
    let dims = d.dimensions();
    let mut read: Vec<&str> = dims.found.iter().map(|x| x.text.as_str()).collect();
    read.sort();
    // the level under "Vorrat" is underlined: no dimension
    assert_eq!(read, ["2,80", "3,50", "3,60", "9,98"]);
    let Some(Fit::Stretched(st)) = dims.scale.as_ref().map(|s| &s.fit) else {
        panic!("{:?}", dims.scale)
    };
    assert!((st.x.scale * 90.0 - 1.0).abs() < 0.02, "{}", st.x.scale);
    assert!((st.y.scale * 125.0 - 1.0).abs() < 0.02, "{}", st.y.scale);
    let (found, rf) = rooms_by_dimensions(&d);
    check_sketch_rooms(&found);
    // a click on the hatched part: a hatched region, no room
    let hatched = rf.room_at((1.6, 2.1)).expect("the hatched part");
    assert!(hatched.hatched, "{hatched:?}");
    // the levels are no names
    assert!(found
        .iter()
        .all(|r| !r.name.as_deref().unwrap_or("").contains("1,80")));
}

#[test]
fn sketch_without_dimensions_keeps_its_band() {
    // the same picture with one scale and the dimension lines as walls:
    // the band between the building and the dimension lines is a region
    let d = sketch();
    let (found, _, _) = rooms(&d, Some(0.01), |_| {});
    assert!(
        found.len() >= 3,
        "{:?}",
        found.iter().map(|r| r.area).collect::<Vec<_>>()
    );
}

/// With the text recognition models (`tmp/ocr/models/{det,rec}` or
/// `OCR_MODELS`), the sketch read end to end; skipped without them.
#[cfg(feature = "ocr")]
#[test]
fn sketch_read_by_text_recognition() {
    let Some(ocr) = ocr_models() else {
        eprintln!("OCR models not here, skipped");
        return;
    };
    let img = image::open(format!("{DIR}/sketch_not_to_scale.png"))
        .unwrap()
        .to_rgb8();
    let mut d = sketch();
    read_texts(&ocr, &img, &mut d);
    let (found, _) = rooms_by_dimensions(&d);
    check_sketch_rooms(&found);
}

/// A real cellar plan (a picture drawn with an office program, not to
/// scale; the user's own, not in git): `tmp/floorplans/keller.jpg`.
#[cfg(feature = "ocr")]
#[test]
fn cellar_plan_picture() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let (Some(ocr), Ok(img)) = (
        ocr_models(),
        image::open(format!("{root}/tmp/floorplans/keller.jpg")),
    ) else {
        eprintln!("OCR models or the cellar plan not here, skipped");
        return;
    };
    let img = img.to_rgb8();
    let mut d = Drawing::from_picture(img.as_raw(), img.width() as usize, img.height() as usize, 3);
    read_texts(&ocr, &img, &mut d);
    let (found, _) = rooms_by_dimensions(&d);
    let get = |n: &str| {
        found
            .iter()
            .find(|r| r.name.as_deref() == Some(n))
            .unwrap_or_else(|| {
                panic!(
                    "{n} in {:?}",
                    found.iter().map(|r| &r.name).collect::<Vec<_>>()
                )
            })
    };
    assert_eq!(found.len(), 2);
    // the rooms as drawn, fixtures in them included: Keller 1 with its
    // boiler box (2,97 × 3,60 written; the drawn faces lie a little outside
    // the dimension's extension lines), Keller 2 with its stair landing
    assert!(
        (get("Keller 1").area - 11.7).abs() < 0.4,
        "{}",
        get("Keller 1").area
    );
    assert!(
        (get("Keller 2").area - 11.7).abs() < 0.5,
        "{}",
        get("Keller 2").area
    );
}

#[cfg(feature = "ocr")]
fn ocr_models() -> Option<eulumdat_digitize::ocr::Ocr> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let dir = std::env::var("OCR_MODELS").unwrap_or_else(|_| format!("{root}/tmp/ocr/models"));
    let det = std::fs::read(format!("{dir}/det/inference.onnx")).ok()?;
    let rec = std::fs::read(format!("{dir}/rec/inference.onnx")).ok()?;
    let dict = std::fs::read_to_string(format!("{dir}/rec/dict.txt")).ok()?;
    eulumdat_digitize::ocr::Ocr::new(det, rec, &dict).ok()
}

#[cfg(feature = "ocr")]
fn read_texts(ocr: &eulumdat_digitize::ocr::Ocr, img: &image::RgbImage, d: &mut Drawing) {
    let lines = ocr
        .read_large(
            eulumdat_digitize::ocr::Picture {
                data: img.as_raw(),
                width: img.width() as usize,
                height: img.height() as usize,
                channels: 3,
            },
            |_, _| true,
        )
        .unwrap();
    for l in lines {
        d.add_read_text(
            &l.text,
            (l.x0 as f64, l.y0 as f64, l.x1 as f64, l.y1 as f64),
            l.turn,
        );
    }
}

// ---------------------------------------------------------------------------
// A flat's bathroom, WC and kitchen (make_flat.py): fixtures drawn against
// the walls belong to the rooms, and are told apart.

/// (rooms: name, area), (fixtures: kind, x, y from the building's corner).
type FlatOracle = (Vec<(String, f64)>, Vec<(String, f64, f64)>);

fn flat_oracle() -> FlatOracle {
    let text = std::fs::read_to_string(format!("{DIR}/flat_rooms.json")).unwrap();
    let (rooms_txt, fix_txt) = text.split_once("\"fixtures\"").unwrap();
    let num = |part: &str, key: &str| -> f64 {
        part.split(&format!("\"{key}\": "))
            .nth(1)
            .unwrap()
            .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
            .next()
            .unwrap()
            .parse()
            .unwrap()
    };
    let rooms = rooms_txt
        .split("\"name\": \"")
        .skip(1)
        .map(|p| (p.split('"').next().unwrap().to_string(), num(p, "area")))
        .collect();
    let fixtures = fix_txt
        .split("\"kind\": \"")
        .skip(1)
        .map(|p| {
            (
                p.split('"').next().unwrap().to_string(),
                num(p, "x"),
                num(p, "y"),
            )
        })
        .collect();
    (rooms, fixtures)
}

/// Every room at its area (`tol` of it) and every fixture of the oracle
/// found within 30 cm of its place (the worktop anywhere: it is one run).
fn check_flat(found: &[RoomOutline], tol: f64) {
    let (rooms, fixtures) = flat_oracle();
    let names: Vec<_> = found.iter().map(|r| r.name.clone()).collect();
    assert_eq!(found.len(), 3, "{names:?}");
    for (name, area) in &rooms {
        let r = found
            .iter()
            .find(|r| r.name.as_deref() == Some(name.as_str()))
            .unwrap_or_else(|| panic!("{name} not in {names:?}"));
        assert!(
            (r.area - area).abs() <= tol * area,
            "{name}: {:.3} m² for {area}",
            r.area
        );
    }
    // the plan's frame: the bathroom's north-west corner is at 0.24, 0.24
    let bath = found
        .iter()
        .find(|r| r.name.as_deref() == Some("Bad/WC"))
        .unwrap();
    let ox = bath.polygon.iter().map(|p| p.0).fold(f64::MAX, f64::min) - 0.24;
    let oy = bath.polygon.iter().map(|p| p.1).fold(f64::MAX, f64::min) - 0.24;
    let all: Vec<_> = found.iter().flat_map(|r| r.fixtures.iter()).collect();
    let seen: Vec<_> = all
        .iter()
        .map(|f| (f.kind.id(), (f.centre.0 - ox, f.centre.1 - oy)))
        .collect();
    for (kind, x, y) in fixtures {
        assert!(
            all.iter().any(|f| f.kind.id() == kind
                && (kind == "worktop" || (f.centre.0 - ox - x).hypot(f.centre.1 - oy - y) < 0.3)),
            "{kind} at {x}, {y} not found: {seen:?}"
        );
    }
    assert_eq!(all.len(), 10, "{seen:?}");
}

#[test]
fn fixtures_belong_to_their_rooms() {
    let d =
        Drawing::from_svg(&std::fs::read_to_string(format!("{DIR}/flat.svg")).unwrap()).unwrap();
    let (found, _, _) = rooms(&d, None, |_| {});
    check_flat(&found, 0.002);
}

#[test]
fn fixtures_of_a_plan_picture() {
    let img = image::open(format!("{DIR}/flat_100dpi.png"))
        .unwrap()
        .to_rgb8();
    let mut d = Drawing::from_picture(img.as_raw(), img.width() as usize, img.height() as usize, 3);
    // the room names as text recognition gives them (pixels at 100 dpi of
    // an A4 sheet at 1:50: 20 mm margin, 20 mm per metre)
    let px = |m: f64| (20.0 + m * 20.0) * 100.0 / 25.4;
    for (name, x, y) in [
        ("Bad/WC", 2.34, 1.64),
        ("WC", 2.34, 3.27),
        ("Küche", 2.34, 5.67),
    ] {
        d.add_read_text(name, (px(x), px(y) - 16.0, px(x) + 60.0, px(y) + 2.0), 0);
    }
    let (found, _, _) = rooms(&d, Some(0.0127), |_| {});
    check_flat(&found, 0.015);
}

/// Three rooms with stamps stating their areas, drawn in centimetres but
/// placed as if a unit were half a centimetre: the stamps give the factor
/// (2) back.
#[test]
fn stamps_give_an_unknown_scale() {
    // rooms 4 × 3, 5 × 3 and 3 × 3 m side by side, walls as single lines
    let mut svg =
        String::from(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-50 -50 1300 400">"#);
    for (x0, x1) in [(0, 400), (400, 900), (900, 1200)] {
        svg.push_str(&format!(
            r#"<path d="M{x0} 0 L{x1} 0 L{x1} 300 L{x0} 300 Z" fill="none" stroke="black" stroke-width="2"/>"#
        ));
    }
    for (x, name, area) in [
        (150, "Büro", "12,00"),
        (600, "Labor", "15,00"),
        (1000, "Lager", "9,00"),
    ] {
        svg.push_str(&format!(
            r#"<text x="{x}" y="140" font-size="20">{name}</text><text x="{x}" y="170" font-size="20">{area} m²</text>"#
        ));
    }
    svg.push_str("</svg>");
    let d = Drawing::from_svg(&svg).unwrap();
    let hidden = d.default_hidden();
    let pl = Placement::fit(&d, &hidden, 0.005, 0.0);
    let rf = RoomFinder::new(&d, &pl, &FindSettings::new(hidden.clone())).unwrap();
    let (k, n) = rf.stamp_scale().expect("a scale from the stamps");
    assert_eq!(n, 3);
    assert!((k - 2.0).abs() < 0.03, "{k}");
    // at that scale the rooms are found at their stated areas, named
    let pl = Placement::fit(&d, &hidden, 0.005 * k, 0.0);
    let found = RoomFinder::new(&d, &pl, &FindSettings::new(hidden))
        .unwrap()
        .all_rooms();
    for (name, area) in [("Büro", 12.0), ("Labor", 15.0), ("Lager", 9.0)] {
        let r = found
            .iter()
            .find(|r| r.name.as_deref() == Some(name))
            .unwrap_or_else(|| {
                panic!(
                    "{name}: {:?}",
                    found.iter().map(|r| &r.name).collect::<Vec<_>>()
                )
            });
        assert!((r.area - area).abs() < 0.03 * area, "{name}: {}", r.area);
        assert_eq!(r.stated_area, Some(area));
    }
}

/// A scan stored in two strips is put together over both boxes.
#[test]
fn a_scan_in_strips() {
    use eulumdat_digitize::floorplan::compose_pictures;
    // two 4 × 2 strips, the upper black, the lower white, over 0..8 × 0..8
    let black = [0u8, 0, 0, 255].repeat(8);
    let white = vec![255u8; 32];
    let (px, w, h, frame) = compose_pictures(vec![
        (black, 4, 2, (0.0, 0.0, 8.0, 4.0)),
        (white, 4, 2, (0.0, 4.0, 8.0, 8.0)),
    ])
    .unwrap();
    assert_eq!((w, h, frame), (4, 4, (0.0, 0.0, 8.0, 8.0)));
    assert!(px[..32].chunks(4).all(|p| p[0] == 0));
    assert!(px[32..].chunks(4).all(|p| p[0] == 255));
}
