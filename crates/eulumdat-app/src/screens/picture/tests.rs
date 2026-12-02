//! The picture screen driven like a renderer and a shell drive it, on a
//! chart drawn here.

use super::*;
use crate::ui::node::{GraphicProps, Kind};
use crate::ui::{EventKind, Runner, Session, UiEvent, Value};

/// A chart of 300 × 200 pixels: white, a grey frame, an orange and a blue
/// curve; as a PNG.
pub(crate) fn chart_png() -> Vec<u8> {
    let (w, h) = (300u32, 200u32);
    let mut picture = image::RgbaImage::from_pixel(w, h, image::Rgba([255, 255, 255, 255]));
    for x in 20..280 {
        for y in [20, 180] {
            picture.put_pixel(x, y, image::Rgba([120, 120, 120, 255]));
        }
        let t = f64::from(x - 20) / 260.0;
        // orange: a hump; blue: a slope
        let orange = 170.0 - 130.0 * (std::f64::consts::PI * t).sin();
        let blue = 60.0 + 100.0 * t;
        for (y, rgb) in [(orange, [240, 120, 20]), (blue, [30, 90, 220])] {
            for dy in 0..3 {
                picture.put_pixel(x, y as u32 + dy, image::Rgba([rgb[0], rgb[1], rgb[2], 255]));
            }
        }
    }
    let mut png = Vec::new();
    picture
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    png
}

fn open() -> Session<PictureColours> {
    Session::open(Env::new("en"), &Vec::new())
}

fn pick(s: &mut Session<PictureColours>, token: &str) {
    s.dispatch(UiEvent::new(
        "open",
        EventKind::File {
            token: token.into(),
            name: "chart.png".into(),
            size: 1,
        },
    ));
}

fn drag_box(s: &mut Session<PictureColours>, from: [f64; 2], to: [f64; 2]) {
    for (phase, at) in [
        (PointerPhase::Down, from),
        (
            PointerPhase::Move,
            [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0],
        ),
        (PointerPhase::Up, to),
    ] {
        s.dispatch(UiEvent::new(
            "picture",
            EventKind::Pointer {
                phase,
                x: at[0],
                y: at[1],
                px_per_unit: 2.0,
                button: 0,
                mods: 0,
            },
        ));
    }
}

fn picture(s: &Session<PictureColours>) -> GraphicProps {
    match &s.table().get("picture").expect("the picture").kind {
        Kind::Graphic(p) => p.clone(),
        _ => panic!("a graphic"),
    }
}

#[test]
fn a_picked_file_is_read_shown_and_searched() {
    let mut s = open();
    assert_eq!(s.table().problems(), Vec::<String>::new());
    assert!(s.table().get("picture").is_none());
    // picked: the shell is asked for its bytes
    pick(&mut s, "t7");
    assert_eq!(s.take_effects(), [Effect::ReadFile { token: "t7".into() }]);
    // bytes of another file are not this one's
    s.give("file:other", chart_png());
    assert!(s.model().picture.is_none());
    s.give("file:t7", chart_png());
    let p = s.model().picture.clone().expect("the picture");
    assert_eq!(
        (p.width, p.height, p.mime.as_str()),
        (300, 200, "image/png")
    );
    let g = picture(&s);
    assert_eq!(g.world, [0.0, 0.0, 300.0, 200.0]);
    assert_eq!(g.claims, Claims::Drag);
    assert!(
        matches!(s.resource("file"), Some(Resource::Bytes { mime, bytes }) if mime == "image/png" && bytes == chart_png())
    );
    // a box round the plot: both curves are found, the strongest traced
    drag_box(&mut s, [10.0, 10.0], [290.0, 190.0]);
    assert_eq!(s.model().area, Some([10.0, 10.0, 290.0, 190.0]));
    let found: Vec<[u8; 3]> = s.model().colours.iter().map(|c| c.rgb).collect();
    assert_eq!(found.len(), 2, "{found:?}");
    let is =
        |rgb: [u8; 3], like: [i32; 3]| (0..3).all(|i| (i32::from(rgb[i]) - like[i]).abs() < 24);
    assert!(
        found.iter().any(|c| is(*c, [240, 120, 20])) && found.iter().any(|c| is(*c, [30, 90, 220]))
    );
    assert_eq!(s.model().chosen, Some(0));
    assert!(s.model().curve.len() > 200, "{}", s.model().curve.len());
    // the other colour: its curve is another
    let first = s.model().curve.clone();
    s.dispatch(UiEvent::change("colour", Value::Text("1".into())));
    assert_eq!(s.model().chosen, Some(1));
    assert!(s.model().curve.len() > 200 && s.model().curve != first);
    // drawn over the picture: the box and the curve
    let paths = picture(&s)
        .overlay
        .iter()
        .filter(|op| matches!(op, DrawOp::Path { .. }))
        .count();
    assert_eq!(paths, 2);
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn the_blue_curve_is_the_slope_that_was_drawn() {
    let p = decode("chart.png", chart_png()).unwrap();
    let area = [10.0, 10.0, 290.0, 190.0];
    let found = colours_in(&p, area);
    let blue = found.iter().find(|c| c.rgb[2] > 180).expect("blue");
    let curve = trace(&p, area, blue.rgb);
    // y = 60 + 100 t (three pixels thick: its middle a pixel and a half lower)
    for point in curve.iter().step_by(40) {
        let t = (point[0] - 0.5 - 20.0) / 260.0;
        let expected = (60.0 + 100.0 * t).floor() + 1.5;
        assert!(
            (point[1] - expected).abs() <= 1.0,
            "{point:?} vs {expected}"
        );
    }
}

#[test]
fn what_is_no_picture_says_so_and_an_empty_box_finds_nothing() {
    let mut s = open();
    pick(&mut s, "t1");
    s.give("file:t1", b"not a picture".to_vec());
    assert!(s.model().picture.is_none() && !s.model().error.is_empty());
    assert!(s.table().get("error").is_some());
    // a file that could not be read
    pick(&mut s, "t2");
    s.give("file:t2", Vec::new());
    assert!(!s.model().error.is_empty());
    // a picture, and a box where nothing is drawn
    pick(&mut s, "t3");
    s.give("file:t3", chart_png());
    drag_box(&mut s, [2.0, 2.0], [15.0, 15.0]);
    assert!(s.model().colours.is_empty());
    assert!(s.table().get("none").is_some());
}

#[test]
fn on_threads_the_steps_show_as_work_and_arrive() {
    let mut s = open();
    let (tx, woken) = std::sync::mpsc::channel();
    let tx = std::sync::Mutex::new(tx);
    s.set_runner(Runner::threads(move || {
        let _ = tx.lock().unwrap().send(());
    }));
    let until = |s: &mut Session<PictureColours>,
                 done: &dyn Fn(&Session<PictureColours>) -> bool| {
        for _ in 0..400 {
            if done(s) {
                return;
            }
            let _ = woken.recv_timeout(std::time::Duration::from_millis(25));
            s.poll();
        }
        panic!("the work never came back");
    };
    pick(&mut s, "t1");
    s.give("file:t1", chart_png());
    until(&mut s, &|s| s.model().picture.is_some());
    drag_box(&mut s, [10.0, 10.0], [290.0, 190.0]);
    until(&mut s, &|s| !s.model().curve.is_empty());
    assert_eq!(s.model().colours.len(), 2);
    assert!(s.table().get("working").is_none(), "nothing runs any more");
}

fn fetches(effects: Vec<Effect>) -> Vec<String> {
    effects
        .into_iter()
        .filter_map(|e| match e {
            Effect::Fetch { id, url } => {
                assert_eq!(id, url, "an asset is known by its path");
                Some(id)
            }
            _ => None,
        })
        .collect()
}

#[test]
fn reading_the_text_asks_the_shell_for_the_recognitions_files() {
    let mut s = open();
    pick(&mut s, "t1");
    s.give("file:t1", chart_png());
    s.take_effects();
    assert!(s.table().get("read").is_some_and(|n| n.enabled));
    s.dispatch(UiEvent::press("read"));
    // the three files, once
    assert_eq!(fetches(s.take_effects()), OCR_FILES);
    let Kind::Progress(p) = &s.table().get("reading").expect("it says so").kind else {
        panic!()
    };
    assert!(p.cancellable && p.fraction.is_none());
    assert!(
        !s.table().get("read").unwrap().enabled,
        "one reading at a time"
    );
    // a shell that has none of them: said so, and asked again next time
    s.give(OCR_FILES[0], Vec::new());
    assert!(s.table().get("reading").is_none());
    assert!(s.model().text_error.contains("ocr/det.onnx"));
    assert!(s.table().get("text_error").is_some());
    s.give(OCR_FILES[1], b"late".to_vec());
    assert!(!s.working(), "nothing starts by itself any more");
    s.dispatch(UiEvent::press("read"));
    assert_eq!(fetches(s.take_effects()), OCR_FILES);
    assert!(s.model().text_error.is_empty());
    // files that are not what they should be: the reading fails, and says why
    for file in OCR_FILES {
        s.give(file, b"no model".to_vec());
    }
    assert!(s.table().get("reading").is_none());
    assert!(
        s.model().text_error.contains("detection model"),
        "{}",
        s.model().text_error
    );
    assert!(s.model().lines.is_none());
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn a_reading_stopped_while_its_files_are_fetched_does_not_start() {
    let mut s = open();
    pick(&mut s, "t1");
    s.give("file:t1", chart_png());
    s.dispatch(UiEvent::press("read"));
    assert!(s.table().get("reading").is_some());
    // the ✕ of the progress line
    s.dispatch(UiEvent::press("reading"));
    assert!(s.table().get("reading").is_none());
    assert!(s.table().get("read").unwrap().enabled);
    for file in OCR_FILES {
        s.give(file, b"no model".to_vec());
    }
    assert!(!s.working() && s.model().text_error.is_empty());
}

/// The text recognition's files on this machine (not in git: 21 MB,
/// `scripts/fetch-ocr-models.py`), or nothing.
fn recognition_files() -> Option<[Vec<u8>; 3]> {
    let folder = std::env::var("CANDELABRA_ASSETS")
        .unwrap_or_else(|_| format!("{}/../eulumdat-wasm/src/static", env!("CARGO_MANIFEST_DIR")));
    let read = |file: &str| std::fs::read(format!("{folder}/{file}")).ok();
    Some([
        read(OCR_FILES[0])?,
        read(OCR_FILES[1])?,
        read(OCR_FILES[2])?,
    ])
}

#[test]
fn the_axis_labels_of_a_chart_are_read() {
    let Some(files) = recognition_files() else {
        eprintln!("skipped: the text recognition's files are not here");
        return;
    };
    // the strip with the wavelength labels of the grow lamp chart
    let chart = image::open(format!(
        "{}/../eulumdat-digitize/tests/fixtures/grow_lamp_chart_half.png",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
    .crop_imm(0, 640, 1372, 102);
    let mut png = Vec::new();
    chart
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let mut s = open();
    pick(&mut s, "t1");
    s.give("file:t1", png);
    s.dispatch(UiEvent::press("read"));
    assert_eq!(fetches(s.take_effects()).len(), 3);
    let [det, rec, dict] = files;
    s.give(OCR_FILES[0], det);
    s.give(OCR_FILES[2], dict);
    assert!(
        s.model().lines.is_none() && !s.working(),
        "one file is missing still"
    );
    s.give(OCR_FILES[1], rec);
    let lines = s.model().lines.clone().expect("the text is read");
    let texts: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
    for label in ["200", "300", "400", "500", "600", "700", "800"] {
        assert!(texts.contains(&label), "{label} in {texts:?}");
    }
    assert!(lines.iter().all(|l| l.confidence > 0.5));
    // where each line stands: left to right as the labels are
    let at = |label: &str| lines.iter().find(|l| l.text == label).unwrap().rect;
    assert!(at("200")[0] < at("400")[0] && at("400")[0] < at("800")[0]);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    assert!(s.table().get("reading").is_none());
    assert!(
        matches!(&s.table().get("read_done").unwrap().kind, Kind::Label(l) if l.text.contains(&lines.len().to_string()))
    );
    let boxes = picture(&s)
        .overlay
        .iter()
        .filter(|op| matches!(op, DrawOp::Path { stroke, .. } if stroke == "#16a34a"))
        .count();
    assert_eq!(boxes, lines.len());
    // copied as text
    s.dispatch(UiEvent::press("copy_text"));
    assert!(
        matches!(&s.take_effects()[..], [Effect::CopyText { text }] if text.lines().count() == lines.len())
    );
    // again: the reader is kept, nothing is fetched
    s.dispatch(UiEvent::press("read"));
    assert_eq!(fetches(s.take_effects()), Vec::<String>::new());
    assert_eq!(s.model().lines.as_ref().map(Vec::len), Some(lines.len()));
    // another picture: its text is not the old one's
    pick(&mut s, "t2");
    s.give("file:t2", chart_png());
    assert!(s.model().lines.is_none() && s.table().get("text").is_none());
}
