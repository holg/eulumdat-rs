//! Graphics and tables to edit in the egui renderer, driven with pointer and
//! key input: a handle dragged, taps, the camera, a luminaire moved on the
//! Interior plan, cells typed into.

use candelabra_desktop::screen::ScreenUi;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use eulumdat_app::screens::gallery::Gallery;
use eulumdat_app::screens::intensity::IntensityTable;
use eulumdat_app::screens::interior_plan::InteriorPlan;
use eulumdat_app::ui::{Env, Kind};

fn screen(
    route: &str,
    link: &[(&str, &str)],
    wire: bool,
    size: [f32; 2],
) -> Harness<'static, ScreenUi> {
    let link: Vec<(String, String)> = link
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let mut screen = ScreenUi::open(route, Env::new("en"), &link).expect("the screen");
    screen.wire = wire;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(size[0], size[1]))
        .with_context_setup(candelabra_desktop::setup)
        .allow_missing_glyphs()
        .build_ui_state(|ui, screen: &mut ScreenUi| screen.show(ui), screen);
    harness.run_steps(4);
    harness
}

/// Press at `from`, move to `to` in steps, let go.
fn drag(h: &mut Harness<'_, ScreenUi>, from: egui::Pos2, to: egui::Pos2) {
    h.hover_at(from);
    h.run_steps(2);
    h.drag_at(from);
    h.run_steps(2);
    for i in 1..=6 {
        h.hover_at(from + (to - from) * (i as f32 / 6.0));
        h.run_steps(1);
    }
    h.drop_at(to);
    h.run_steps(3);
}

fn tap(h: &mut Harness<'_, ScreenUi>, at: egui::Pos2) {
    h.hover_at(at);
    h.run_steps(2);
    h.drag_at(at);
    h.run_steps(1);
    h.drop_at(at);
    h.run_steps(3);
}

fn the_gallerys_graphic(wire: bool) {
    let mut h = screen("gallery", &[("tab", "graphics")], wire, [900.0, 900.0]);
    let model = |h: &Harness<'_, ScreenUi>| h.state().model(|m: &Gallery| m.clone()).unwrap();
    // the picture's place: its world is 120 × 80
    let picture = h.get_by_label("A room with a luminaire to drag").rect();
    let per_unit = picture.width() / 120.0;
    assert!((picture.height() / 80.0 - per_unit).abs() < 0.01);
    let lamp = h.get_by_role_and_label(Role::Button, "L").rect().center();
    let expected = picture.min + egui::vec2(60.0, 40.0) * per_unit;
    assert!((lamp - expected).length() < 1.5, "{lamp:?} {expected:?}");
    // grabbed off its centre and dragged: it moves by what the pointer moved
    let grab = lamp + egui::vec2(3.0, -2.0);
    drag(&mut h, grab, grab + egui::vec2(20.0, 10.0) * per_unit);
    let at = model(&h).handle;
    assert!(
        (at[0] - 80.0).abs() < 0.5 && (at[1] - 50.0).abs() < 0.5,
        "{at:?}"
    );
    // dragged out of the room: the screen holds it at the wall
    let lamp = h.get_by_role_and_label(Role::Button, "L").rect().center();
    drag(&mut h, lamp, egui::pos2(picture.right() + 40.0, lamp.y));
    assert_eq!(model(&h).handle[0], 110.0);
    // and back to the middle of the room
    let lamp = h.get_by_role_and_label(Role::Button, "L").rect().center();
    drag(&mut h, lamp, lamp - egui::vec2(50.0, 0.0) * per_unit);
    assert!((model(&h).handle[0] - 60.0).abs() < 0.5);
    // a tap on empty space is the screen's
    assert!(model(&h).taps.is_empty());
    let spot = picture.min + egui::vec2(30.0, 60.0) * per_unit;
    tap(&mut h, spot);
    let taps = model(&h).taps;
    assert_eq!(taps.len(), 1);
    assert!(
        (taps[0][0] - 30.0).abs() < 0.5 && (taps[0][1] - 60.0).abs() < 0.5,
        "{taps:?}"
    );
    // the camera: closer by its button, then the handle drags in the
    // world's measure and a drag on empty space is no tap
    // (the page's second picture has its own buttons: the first are the plan's)
    for _ in 0..2 {
        h.get_all_by_role_and_label(Role::Button, "Zoom in")
            .next()
            .expect("the plan's zoom button")
            .click();
        h.run_steps(3);
    }
    let zoom = 1.5_f32 * 1.5;
    let lamp = h.get_by_role_and_label(Role::Button, "L").rect().center();
    let before = model(&h).handle;
    assert!(picture.contains(lamp), "the lamp is in the zoomed picture");
    drag(&mut h, lamp, lamp - egui::vec2(10.0, 0.0) * per_unit * zoom);
    let after = model(&h).handle;
    assert!(
        (before[0] - after[0] - 10.0).abs() < 0.5,
        "{before:?} → {after:?}"
    );
    let lamp = h.get_by_role_and_label(Role::Button, "L").rect().center();
    let start = picture.center() + egui::vec2(0.0, -60.0);
    drag(&mut h, start, start + egui::vec2(-40.0, 30.0));
    let moved = h.get_by_role_and_label(Role::Button, "L").rect().center();
    assert!(
        ((moved - lamp) - egui::vec2(-40.0, 30.0)).length() < 2.0,
        "{lamp:?} → {moved:?}"
    );
    assert_eq!(model(&h).taps.len(), 1, "a pan is no tap");
    h.get_all_by_role_and_label(Role::Button, "Show all")
        .next()
        .expect("the plan's button")
        .click();
    h.run_steps(3);
    let lamp = h.get_by_role_and_label(Role::Button, "L").rect().center();
    let at = model(&h).handle;
    let expected = picture.min + egui::vec2(at[0] as f32, at[1] as f32) * per_unit;
    assert!((lamp - expected).length() < 1.5, "all is shown again");
}

#[test]
fn a_handle_taps_and_the_camera() {
    the_gallerys_graphic(false);
}

#[test]
fn a_handle_taps_and_the_camera_through_json() {
    the_gallerys_graphic(true);
}

#[test]
fn a_luminaire_dragged_on_the_plan() {
    let mut h = screen(
        "interior-plan",
        &[("l", "12"), ("w", "8")],
        false,
        [900.0, 900.0],
    );
    let moved = |h: &Harness<'_, ScreenUi>| {
        h.state()
            .model(|m: &InteriorPlan| m.luminaires_moved())
            .unwrap()
    };
    let first = |h: &Harness<'_, ScreenUi>| {
        h.state()
            .model(|m: &InteriorPlan| m.result().unwrap().layout.positions()[0])
            .unwrap()
    };
    let (x0, y0) = first(&h);
    assert_eq!(moved(&h), 0);
    // pixels per metre: the plan's picture is the room's frame
    let picture = h.get_by_role_and_label(Role::Image, "Plan View").rect();
    let Kind::Graphic(p) = &h.state().node("plan").expect("the plan").kind else {
        panic!("the plan is a graphic");
    };
    let per_m = picture.width() / p.world[2] as f32;
    let lamp = h.get_by_role_and_label(Role::Button, "l0").rect().center();
    drag(&mut h, lamp, lamp + egui::vec2(1.5, 1.0) * per_m);
    assert_eq!(moved(&h), 1);
    let (x1, y1) = first(&h);
    assert!(
        (x1 - x0 - 1.5).abs() < 0.05 && (y1 - y0 - 1.0).abs() < 0.05,
        "({x0}, {y0}) → ({x1}, {y1})"
    );
    // the results followed, and the bar offers to put it back
    assert!(h.state().node("moved").is_some());
    h.get_by_label_contains("Reset positions").click();
    h.run_steps(3);
    assert_eq!(moved(&h), 0);
    assert_eq!(first(&h), (x0, y0));
}

#[test]
fn cells_typed_into() {
    // the gallery's small table
    let mut h = screen("gallery", &[("tab", "output")], false, [900.0, 1400.0]);
    let rooms = |h: &Harness<'_, ScreenUi>| h.state().model(|m: &Gallery| m.rooms.clone()).unwrap();
    let cell = "Height (m), Office";
    h.get_by_label(cell).focus();
    h.run_steps(2);
    h.get_by_label(cell).set_text_value_accesskit("0,85");
    h.run_steps(2);
    assert_eq!(rooms(&h)[0][1], 0.75, "not told while it is typed");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(rooms(&h)[0][1], 0.85);
    assert_eq!(h.get_by_label(cell).value().as_deref(), Some("0.85"));
    assert!(
        h.get_by_label("Height (m), Corridor").is_focused(),
        "Enter goes down the column"
    );
    // what is no number is not taken
    h.get_by_label("Height (m), Corridor")
        .set_text_value_accesskit("high");
    h.run_steps(2);
    h.get_by_label("Target (lx), Stairs").focus();
    h.run_steps(3);
    assert_eq!(rooms(&h)[1][1], 0.0);
    assert_eq!(
        h.get_by_label("Height (m), Corridor").value().as_deref(),
        Some("0.00"),
        "the cell shows what the screen says again"
    );

    // a table as large as they come: only the rows in sight are there
    let mut h = screen(
        "intensity-table",
        &[("sample", "full")],
        false,
        [1700.0, 700.0],
    );
    let value = |h: &Harness<'_, ScreenUi>, c: usize, g: usize| {
        h.state()
            .model(|m: &IntensityTable| m.ldt.as_ref().unwrap().intensities[c][g])
            .unwrap()
    };
    assert!(h.query_by_label("15, 5").is_some());
    assert!(
        h.query_by_label("15, 170").is_none(),
        "rows out of sight are not built"
    );
    h.get_by_label("15, 5").focus();
    h.run_steps(2);
    h.get_by_label("15, 5").set_text_value_accesskit("123,5");
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(value(&h, 1, 2), 123.5);
    assert!(h.get_by_label("15, 7.5").is_focused());
}

/// A chart of 300 × 200 pixels as a PNG file: white, an orange hump and a
/// blue slope.
fn chart_file(name: &str) -> std::path::PathBuf {
    let mut picture = image::RgbaImage::from_pixel(300, 200, image::Rgba([255, 255, 255, 255]));
    for x in 20..280u32 {
        let t = f64::from(x - 20) / 260.0;
        let orange = 170.0 - 130.0 * (std::f64::consts::PI * t).sin();
        let blue = 60.0 + 100.0 * t;
        for (y, rgb) in [(orange, [240, 120, 20]), (blue, [30, 90, 220])] {
            for dy in 0..3 {
                picture.put_pixel(x, y as u32 + dy, image::Rgba([rgb[0], rgb[1], rgb[2], 255]));
            }
        }
    }
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    picture.save(&path).expect("the chart is written");
    path
}

/// A picture file opened, a box dragged on it, a colour chosen: the file is
/// read by the shell, the work runs on threads and comes back by itself.
#[test]
fn a_chart_picture_opened_and_searched() {
    use eulumdat_app::screens::picture::PictureColours;
    use eulumdat_app::ui::{EventKind, UiEvent};
    let path = chart_file("egui-chart.png");
    let mut h = screen("picture-colours", &[], false, [900.0, 800.0]);
    let model =
        |h: &Harness<'_, ScreenUi>| h.state().model(|m: &PictureColours| m.clone()).unwrap();
    // frames until the work beside the UI has brought what is waited for
    let until = |h: &mut Harness<'_, ScreenUi>, done: &dyn Fn(&PictureColours) -> bool| {
        for _ in 0..400 {
            if done(&h.state().model(|m: &PictureColours| m.clone()).unwrap()) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
            h.run_steps(1);
        }
        panic!("the work never came back");
    };
    // as the file dialog tells it: the file's path is its token
    h.state_mut().send(UiEvent::new(
        "open",
        EventKind::File {
            token: path.to_string_lossy().into_owned(),
            name: "egui-chart.png".into(),
            size: 0,
        },
    ));
    until(&mut h, &|m| m.picture.is_some());
    h.run_steps(3);
    let picture = model(&h).picture.unwrap();
    assert_eq!((picture.width, picture.height), (300, 200));
    // the picture on the screen: a box dragged round the plot
    let shown = h
        .get_by_role_and_label(Role::Image, "egui-chart.png")
        .rect();
    let per_px = shown.width() / 300.0;
    let at = |x: f32, y: f32| shown.min + egui::vec2(x, y) * per_px;
    drag(&mut h, at(10.0, 10.0), at(290.0, 190.0));
    until(&mut h, &|m| !m.curve.is_empty());
    let m = model(&h);
    let area = m.area.expect("a box");
    assert!(
        (area[0] - 10.0).abs() < 1.5 && (area[3] - 190.0).abs() < 1.5,
        "{area:?}"
    );
    assert_eq!(m.colours.len(), 2);
    // the other colour, by its chip
    let first = m.curve.clone();
    let other = format!("{:.0} %", m.colours[1].coverage * 100.0);
    h.get_all_by_role_and_label(Role::Button, other.as_str())
        .last()
        .expect("the second colour's chip")
        .click();
    h.run_steps(3);
    until(&mut h, &|m| {
        m.chosen == Some(1) && !m.curve.is_empty() && m.curve != first
    });
    let _ = std::fs::remove_file(path);
}

/// The picture's text: the recognition's files are the app's own, found in
/// its asset folders; the reading runs on a thread. Without the files the
/// screen says which one is missing.
#[test]
fn the_text_of_a_picture_is_read_with_the_apps_own_files() {
    use eulumdat_app::screens::picture::PictureColours;
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    // the wavelength labels of the grow lamp chart
    let strip = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("egui-labels.png");
    image::open(manifest.join("../eulumdat-digitize/tests/fixtures/grow_lamp_chart_half.png"))
        .expect("the chart")
        .crop_imm(0, 640, 1372, 102)
        .save(&strip)
        .expect("the strip is written");
    let mut h = screen("picture-colours", &[], false, [900.0, 700.0]);
    let until = |h: &mut Harness<'_, ScreenUi>, done: &dyn Fn(&PictureColours) -> bool| {
        for _ in 0..3000 {
            if done(&h.state().model(|m: &PictureColours| m.clone()).unwrap()) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
            h.run_steps(1);
        }
        panic!("the work never came back");
    };
    // an app without the files
    h.state_mut().assets.clear();
    assert!(h.state_mut().open_file(&strip));
    until(&mut h, &|m| m.picture.is_some());
    h.run_steps(3);
    h.get_by_label_contains("Read the text of the picture")
        .click();
    h.run_steps(3);
    until(&mut h, &|m| !m.text_error.is_empty());
    let said = h.state().model(|m: &PictureColours| m.text_error.clone());
    assert!(said.unwrap().contains("ocr/det.onnx"));
    // with them (not in git: 21 MB)
    let assets = manifest.join("../eulumdat-wasm/src/static");
    if !assets.join("ocr/det.onnx").exists() {
        eprintln!("skipped: the text recognition's files are not here");
        return;
    }
    h.state_mut().assets = vec![assets];
    h.get_by_label_contains("Read the text of the picture")
        .click();
    h.run_steps(3);
    until(&mut h, &|m| m.lines.is_some());
    h.run_steps(3);
    let lines = h
        .state()
        .model(|m: &PictureColours| m.lines.clone())
        .flatten()
        .unwrap();
    let texts: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
    assert!(
        texts.contains(&"400") && texts.contains(&"800"),
        "{texts:?}"
    );
    assert!(!h.state().working());
    // said on the screen, with the lines to copy
    h.get_by_label_contains("lines read in");
    h.get_by_label("Copy to Clipboard");
    let _ = std::fs::remove_file(strip);
}

/// A value not on a slider's step stays as it is while the slider is only
/// shown (egui snaps it as it draws: a room of a floor shrank from 19.64 m
/// to 19.5 m by being opened in the designer).
#[test]
fn a_slider_shown_keeps_its_value() {
    use eulumdat_app::screens::interior::InteriorDesigner;
    let mut h = screen(
        "interior",
        &[("l", "19.64"), ("w", "6.10"), ("view", "section")],
        false,
        [1400.0, 1100.0],
    );
    h.run_steps(6);
    let (l, w) = h
        .state()
        .model(|m: &InteriorDesigner| (m.params().length, m.params().width))
        .unwrap();
    assert_eq!((l, w), (19.64, 6.10));
}

/// A zoomable picture fills the window with ⤢ (its handles work there as
/// in its place) and leaves it with ⤢ again or Esc.
#[test]
fn a_picture_fills_the_window() {
    let mut h = screen("gallery", &[("tab", "graphics")], false, [900.0, 900.0]);
    let label = "A room with a luminaire to drag";
    let small = h.get_by_label(label).rect();
    h.get_all_by_role_and_label(Role::Button, "Full window")
        .next()
        .expect("the plan's button")
        .click();
    h.run_steps(4);
    // drawn over everything, as large as the window lets it be (120 × 80:
    // the width of the window, less the margin)
    let full = h
        .get_all_by_label(label)
        .map(|n| n.rect())
        .max_by(|a, b| a.width().total_cmp(&b.width()))
        .expect("the picture");
    assert!(
        full.width() > 860.0 && full.width() > small.width() + 100.0,
        "{small:?} → {full:?}"
    );
    assert!((full.height() / full.width() - 80.0 / 120.0).abs() < 0.01);
    // its handle there is the one the screen hears of
    let lamp = h
        .get_all_by_role_and_label(Role::Button, "L")
        .map(|n| n.rect().center())
        .find(|c| full.contains(*c))
        .expect("the lamp in the full window");
    let per_unit = full.width() / 120.0;
    drag(&mut h, lamp, lamp + egui::vec2(10.0, 0.0) * per_unit);
    let at = h.state().model(|m: &Gallery| m.handle).unwrap();
    assert!((at[0] - 70.0).abs() < 0.5, "{at:?}");
    // the button again: back in its place
    h.get_all_by_role_and_label(Role::Button, "Leave full window")
        .next()
        .expect("the way back")
        .click();
    h.run_steps(4);
    assert!(h
        .query_all_by_role_and_label(Role::Button, "Leave full window")
        .next()
        .is_none());
    // and Esc leaves it too
    h.get_all_by_role_and_label(Role::Button, "Full window")
        .next()
        .unwrap()
        .click();
    h.run_steps(3);
    assert!(h
        .query_all_by_role_and_label(Role::Button, "Leave full window")
        .next()
        .is_some());
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(h
        .query_all_by_role_and_label(Role::Button, "Leave full window")
        .next()
        .is_none());
}
