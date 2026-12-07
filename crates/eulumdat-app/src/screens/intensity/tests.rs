//! The intensity table driven like a renderer drives it.

use super::*;
use crate::app::CandelabraExt;
use crate::ui::node::Kind;
use crate::ui::{EventKind, Session, UiEvent, Value};

fn open(link: &[(&str, &str)]) -> Session<IntensityTable> {
    let link: LinkPairs = link
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    Session::open(Env::new("en"), &link)
}

fn table(s: &Session<IntensityTable>) -> crate::ui::node::TableProps {
    match &s.table().get("values").expect("the table").kind {
        Kind::Table(t) => t.clone(),
        _ => panic!("values is a table"),
    }
}

fn edit(s: &mut Session<IntensityTable>, row: &str, column: &str, text: &str) -> crate::ui::Patch {
    s.dispatch(UiEvent::new(
        "values",
        EventKind::Cell {
            row: row.into(),
            column: column.into(),
            value: Value::Text(text.into()),
        },
    ))
}

#[test]
fn a_row_per_angle_and_a_column_per_stored_plane() {
    let s = open(&[]);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    let ldt = s.model().ldt.clone().expect("the sample");
    let t = table(&s);
    assert_eq!(t.rows.len(), ldt.g_angles.len());
    assert_eq!(t.columns.len(), ldt.intensities.len() + 1);
    assert!(!t.columns[0].editable);
    assert!(t.columns[1..].iter().all(|c| c.editable && c.numeric));
    // the first row: γ = 0 and the planes' values there
    assert_eq!(t.rows[0].cells[0], "0");
    assert_eq!(
        t.rows[0].cells[1].parse::<f64>().unwrap().round(),
        ldt.intensities[0][0].round()
    );
    // the planes are named as the file stores them
    let stored = SymmetryHandler::stored_c_angles(&ldt);
    assert_eq!(t.columns[1].title, plain(stored[0]));
    assert_eq!(
        t.columns.last().unwrap().title,
        plain(stored[ldt.intensities.len() - 1])
    );
}

#[test]
fn a_cell_changes_the_luminaire() {
    let mut s = open(&[]);
    let before = s.model().ldt.clone().unwrap();
    let old = before.intensities[1][3];
    let patch = edit(&mut s, "g3", "c1", "123,5");
    let after = s.model().ldt.clone().unwrap();
    assert_eq!(after.intensities[1][3], 123.5);
    assert_eq!(table(&s).rows[3].cells[2], "123.5");
    // another luminaire now (a host sees that), the old one untouched
    assert!(!Arc::ptr_eq(&before, &after));
    assert_eq!(before.intensities[1][3], old);
    // one node changed: the table
    assert_eq!(
        patch
            .changed
            .iter()
            .map(|n| n.id.as_str())
            .collect::<Vec<_>>(),
        ["values"]
    );
    // the same value again changes nothing
    edit(&mut s, "g3", "c1", "123.5");
    assert!(Arc::ptr_eq(&after, &s.model().ldt.clone().unwrap()));
    // what is no number, below zero or outside the table is not taken
    for (row, column, text) in [
        ("g3", "c1", "bright"),
        ("g3", "c1", "-4"),
        ("g999", "c1", "5"),
        ("g3", "c999", "5"),
        ("g3", "g", "5"),
    ] {
        edit(&mut s, row, column, text);
        assert!(
            Arc::ptr_eq(&after, &s.model().ldt.clone().unwrap()),
            "{row} {column} {text}"
        );
    }
}

#[test]
fn copied_as_text_with_tabs() {
    let mut s = open(&[]);
    s.dispatch(UiEvent::press("copy"));
    let effects = s.take_effects();
    let [Effect::CopyText { text }] = &effects[..] else {
        panic!("{effects:?}");
    };
    let ldt = s.model().ldt.clone().unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), ldt.g_angles.len() + 1);
    assert!(lines[0].starts_with("γ\\C\t"));
    assert_eq!(lines[1].split('\t').count(), ldt.intensities.len() + 1);
}

#[test]
fn hosted_without_a_luminaire_and_in_every_language() {
    let mut s = Session::with_model(Env::new("en"), IntensityTable::hosted());
    assert!(s.table().get("none").is_some() && s.table().get("values").is_none());
    // the editor brings one
    let ldt = open(&[("sample", "road")]).model().ldt.clone().unwrap();
    s.update(|m, _| m.ldt = Some(ldt.clone()));
    assert_eq!(table(&s).rows.len(), ldt.g_angles.len());
    assert!(
        s.table().get("info").is_none(),
        "the editor's tab has the title"
    );
    for lang in ["en", "de", "zh", "fr", "es", "it", "ru", "pt-BR"] {
        let s = Session::<IntensityTable>::open(Env::new(lang), &Vec::new());
        assert_eq!(s.table().problems(), Vec::<String>::new(), "{lang}");
    }
    // a reader of a decimal comma
    let mut env = Env::new("de");
    env.decimal_comma = true;
    let mut s = Session::<IntensityTable>::open(env, &Vec::new());
    edit(&mut s, "g0", "c0", "99,5");
    assert_eq!(table(&s).rows[0].cells[1], "99,5");
}

/// What one edited cell costs in the largest table we ship (run with
/// `--release -- --nocapture`).
#[test]
fn budget_of_an_edit() {
    let mut s = open(&[("sample", "full")]);
    let t = table(&s);
    let cells = t.rows.len() * (t.columns.len() - 1);
    assert_eq!((t.rows.len(), t.columns.len() - 1), (73, 24));
    let steps = 100;
    let mut bytes = 0;
    let start = std::time::Instant::now();
    for i in 0..steps {
        let patch = edit(&mut s, "g5", "c2", &format!("{}", 100 + i));
        bytes += serde_json::to_string(&patch).unwrap().len();
    }
    let per_edit = start.elapsed().as_secs_f64() * 1e6 / steps as f64;
    println!(
        "intensity table: {} × {} = {cells} cells, an edit {per_edit:.0} µs, patch {} bytes",
        t.rows.len(),
        t.columns.len() - 1,
        bytes / steps
    );
    if !cfg!(debug_assertions) {
        assert!(per_edit < 5000.0, "{per_edit} µs per edit");
    }
}

#[test]
fn the_apps_luminaire_is_shown_and_an_edit_is_the_apps() {
    use crate::app::AppCtx;
    use crate::screens::luminaire::sample;
    let app = AppCtx::new();
    let mut s: Session<IntensityTable> = Session::open(Env::new("en").in_app(&app), &Vec::new());
    // no luminaire yet: a sample, an edit stays with the screen
    let before = s.model().ldt.clone().expect("a sample");
    app.set_luminaire(sample("projector").unwrap());
    s.poll();
    let shown = s.model().ldt.clone().unwrap();
    assert!(Arc::ptr_eq(&shown, &app.luminaire().unwrap().ldt));
    assert!(!Arc::ptr_eq(&shown, &before));
    // a cell edited: the app's luminaire has the value, and so has every tool
    let was = shown.intensities[0][2];
    s.dispatch(UiEvent::new(
        "values",
        EventKind::Cell {
            row: "g2".into(),
            column: "c0".into(),
            value: Value::Text(format!("{}", was + 7.0)),
        },
    ));
    let (ldt, rev) = app.ldt();
    assert_eq!(ldt.unwrap().intensities[0][2], was + 7.0);
    assert_eq!(rev, 2);
    assert_eq!(s.model().ldt.as_ref().unwrap().intensities[0][2], was + 7.0);
    // a link that names a sample shows that, whatever the app has
    let alone: Session<IntensityTable> = Session::open(
        Env::new("en").in_app(&app),
        &vec![("sample".to_string(), "road".to_string())],
    );
    assert!(!Arc::ptr_eq(
        alone.model().ldt.as_ref().unwrap(),
        &app.luminaire().unwrap().ldt
    ));
}
