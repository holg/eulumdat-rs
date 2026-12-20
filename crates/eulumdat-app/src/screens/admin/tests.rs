use super::*;
use crate::ui::{Session, UiEvent, Value};

fn change(session: &mut Session<Admin>, node: &str, value: Value) {
    session.dispatch(UiEvent::change(node, value));
}

fn keys(list: &[&str]) -> Value {
    Value::List(list.iter().map(|k| k.to_string()).collect())
}

/// The whole screen works on the settings of its thread.
fn admin() -> Session<Admin> {
    let env = Env::new("en").with_caps(&[CAP_CSS_VARIABLES]);
    Session::<Admin>::open(env, &Vec::new())
}

#[test]
fn a_list_layout_of_ones_own() {
    config::with(Config::default(), || {
        let mut s = admin();
        assert!(s.table().problems().is_empty());
        assert!(s.table().get("same").is_some());
        s.dispatch(UiEvent::press("list/add_layout"));
        assert!(
            s.table().problems().is_empty(),
            "{:?}",
            s.table().problems()
        );
        change(&mut s, "list/own/l0/name", Value::Text("Ours".into()));
        // columns in the order chosen: lumens taken out and put back = last
        change(
            &mut s,
            "list/own/l0/columns",
            keys(&["name", "cct", "power"]),
        );
        change(
            &mut s,
            "list/own/l0/columns",
            keys(&["name", "cct", "power", "lumens", "optics"]),
        );
        change(&mut s, "list/own/l0/diagrams", keys(&["bug", "polar"]));
        change(&mut s, "list/first", Value::Text("Ours".into()));
        let o = &s.model().draft.overview;
        assert_eq!(o.layouts[0].name, "Ours");
        assert_eq!(
            o.layouts[0].columns,
            ["name", "cct", "power", "lumens", "optics"]
        );
        assert_eq!(o.layouts[0].diagrams, ["polar", "bug"]);
        assert_eq!(o.layout, "Ours");
        // it is in use at once, and the overview shows it
        assert_eq!(config::get().overview.layouts.len(), 1);
        assert!(s.take_effects().iter().any(|e| matches!(
            e,
            Effect::Intent { name, .. } if name == intent::APPLY
        )));
        let env = Env::new("en");
        let overview = Session::<crate::screens::overview::Overview>::open(env, &Vec::new());
        assert_eq!(overview.model().layout.key(), "Ours");
        // only the site's own: the built-in ones left out
        change(&mut s, "list/builtin", keys(&[]));
        assert_eq!(s.model().draft.overview.hide_layouts.len(), 3);
        assert_eq!(
            crate::screens::overview::Layout::offered(),
            [crate::screens::overview::Layout::Own(0)]
        );
        // a list keeps a column
        change(&mut s, "list/own/l0/columns", keys(&[]));
        assert_eq!(s.model().draft.overview.layouts[0].columns.len(), 5);
        // the file reads back as the draft
        let text = s.model().text();
        assert_eq!(Config::parse(&text).as_ref(), Ok(&s.model().draft));
        assert!(text.contains("\"hide_layouts\""));
        // removed: the first visit's layout goes with it
        s.dispatch(UiEvent::press("list/own/l0/remove"));
        let o = &s.model().draft.overview;
        assert!(o.layouts.is_empty() && o.layout.is_empty());
        assert!(s.table().problems().is_empty());
    });
}

#[test]
fn parts_tools_and_menus() {
    config::with(Config::default(), || {
        let mut s = admin();
        change(
            &mut s,
            "page/parts",
            keys(&["header", "tabs", "sub-tabs", "back"]),
        );
        assert_eq!(s.model().draft.layout.hide, ["file-line", "drop-zone"]);
        change(
            &mut s,
            "list/parts",
            keys(&["guide", "layout-switch", "diagrams"]),
        );
        assert_eq!(s.model().draft.overview.hide, ["showcase", "sensors"]);
        // a tool switched off, a menu switched off: one list in the file
        let all: Vec<&str> = crate::screens::catalog::catalog_all(s.env(), false)
            .iter()
            .map(|t| t.route)
            .collect();
        let but_quiz: Vec<&str> = all.iter().copied().filter(|r| *r != "quiz").collect();
        change(&mut s, "tools/offered", keys(&but_quiz));
        change(
            &mut s,
            "tools/menus",
            keys(&["file-menu", "theme-editor", "admin"]),
        );
        assert_eq!(s.model().draft.tools.hide, ["quiz", "project-menu"]);
        change(&mut s, "tools/offered", keys(&all));
        assert_eq!(s.model().draft.tools.hide, ["project-menu"]);
        assert!(!config::get().shows("project-menu"));
        // what the file cannot hold is said and not applied
        change(
            &mut s,
            "identity/project_suffix",
            Value::Text("mysite".into()),
        );
        assert!(s.table().get("problem").is_some());
        assert_eq!(config::get().project_suffix, ".candelabra.json");
        change(
            &mut s,
            "identity/project_suffix",
            Value::Text(".mysite.json".into()),
        );
        assert!(s.table().get("problem").is_none());
        assert_eq!(config::get().project_file("Hall"), "Hall.mysite.json");
        // the file's own name
        change(&mut s, "file/file_name", Value::Text(".mysite.json".into()));
        s.take_effects();
        s.dispatch(UiEvent::press("file/save"));
        assert!(s.take_effects().iter().any(|e| matches!(
            e,
            Effect::SaveFile { name, .. } if name == ".mysite.json"
        )));
        assert!(s.table().problems().is_empty());
    });
}

#[test]
fn a_file_opened() {
    config::with(Config::default(), || {
        let mut s = admin();
        let cx_file = Config {
            name: "ACME Light".into(),
            tools: config::Tools {
                only: vec!["interior".into(), "diagrams".into()],
                hide: Vec::new(),
            },
            ..Default::default()
        };
        let text = serde_json::to_string(&cx_file).unwrap();
        s.update(|m, cx| m.open_text("ours.json", &text, cx));
        let d = &s.model().draft;
        assert_eq!(d.name, "ACME Light");
        assert!(d.tools.only.is_empty());
        assert!(d.tools.hide.contains(&"quiz".to_string()));
        assert!(!d.tools.hide.contains(&"interior".to_string()));
        assert!(s.table().get("opened").is_some());
        s.update(|m, cx| m.open_text("bad.json", "{\"nmae\": 1}", cx));
        assert!(s.table().get("open_failed").is_some());
        assert_eq!(s.model().draft.name, "ACME Light");
    });
}

#[test]
fn every_language() {
    for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        config::with(Config::default(), || {
            let env = Env::new(lang).with_caps(&[CAP_CSS_VARIABLES]);
            let mut s = Session::<Admin>::open(env, &Vec::new());
            s.dispatch(UiEvent::press("list/add_layout"));
            assert!(s.table().problems().is_empty(), "{lang}");
        });
    }
}
