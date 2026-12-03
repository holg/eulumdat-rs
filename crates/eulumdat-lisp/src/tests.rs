//! Scripts on a luminaire: read, query, change, export; what the host is
//! asked to do.

use super::*;

const ROAD: &str = include_str!("../../eulumdat-scene/samples/road_luminaire.ldt");

fn run(interp: &mut Interpreter, code: &str) -> Expr {
    interp
        .eval_str(code)
        .unwrap_or_else(|e| panic!("{code}: {e}"))
}

fn with_road() -> (Interpreter, Shared) {
    let (i, s) = create_interpreter();
    state(&s).ldt = Some(Eulumdat::parse(ROAD).unwrap());
    (i, s)
}

#[test]
fn the_interpreter_can_be_kept_by_a_screen() {
    fn send<T: Send>() {}
    send::<Interpreter>();
}

#[test]
fn queries() {
    let (mut i, _st) = with_road();
    assert!(matches!(run(&mut i, "(LDT-FLUX)"), Expr::Real(v) if (v - 33_200.0).abs() < 1.0));
    assert!(matches!(run(&mut i, "(ldt-max)"), Expr::Real(v) if v > 100.0));
    assert!(matches!(run(&mut i, "(LDT-INTENSITY 0 0)"), Expr::Real(v) if v > 0.0));
    let info = run(&mut i, "(LDT-INFO)").to_string();
    assert!(info.contains("flux") && info.contains("33200"), "{info}");
    let c = run(&mut i, "(length (LDT-C-ANGLES))").to_string();
    assert!(c.parse::<i32>().unwrap() > 1, "{c}");
    // arithmetic on what it says
    let w = run(&mut i, "(/ (LDT-FLUX) (LDT-WATTS))").to_string();
    assert!(w.parse::<f64>().unwrap() > 50.0, "{w}");
}

#[test]
fn changes_and_exports() {
    let (mut i, st) = with_road();
    let before = match run(&mut i, "(LDT-MAX)") {
        Expr::Real(v) => v,
        other => panic!("{other}"),
    };
    run(&mut i, "(LDT-SET-NAME \"Road, scripted\")");
    run(&mut i, "(LDT-SCALE 2)");
    run(&mut i, "(LDT-SET-FLUX 1000)");
    {
        // (the guard goes before the next run: a function takes the lock)
        let s = state(&st);
        assert!(s.changed);
        let l = s.ldt.as_ref().unwrap();
        assert_eq!(l.luminaire_name, "Road, scripted");
        assert!((l.max_intensity() - 2.0 * before).abs() < 1e-6);
        assert_eq!(l.lamp_sets[0].total_luminous_flux, 1000.0);
    }
    // exported as text, and read back
    let Expr::String(ies) = run(&mut i, "(LDT-IES)") else {
        panic!("IES text")
    };
    assert!(IesParser::parse(&ies).is_ok());
    let (mut j, js) = create_interpreter();
    j.eval_str(&format!("(LDT-PARSE {:?} \"x.ies\")", ies))
        .unwrap();
    assert_eq!(state(&js).name, "x.ies");
}

#[test]
fn what_the_host_is_asked() {
    let (mut i, st) = with_road();
    run(&mut i, "(APP-SHOW \"diagrams\" \"view\" \"polar\")");
    run(&mut i, "(CAMERA-SET 0 1.6 8 0 0 0)");
    run(&mut i, "(SLEEP 500)");
    run(&mut i, "(CAMERA-ANIMATE 4 2 4 0 0 0 1500)");
    run(&mut i, "(LDT-SAVE \"road.ies\")");
    let c = state(&st).commands.clone();
    assert_eq!(
        c[0],
        AppCommand::Show {
            route: "diagrams".into(),
            link: vec![("view".into(), "polar".into())]
        }
    );
    assert_eq!(
        c[1],
        AppCommand::CameraSet {
            eye: [0.0, 1.6, 8.0],
            target: [0.0; 3]
        }
    );
    assert_eq!(c[2], AppCommand::Sleep { duration_ms: 500.0 });
    assert!(
        matches!(&c[3], AppCommand::CameraAnimate { duration_ms, .. } if *duration_ms == 1500.0)
    );
    assert!(
        matches!(&c[4], AppCommand::Save { name, text } if name == "road.ies" && text.starts_with("IES"))
    );
}

#[test]
fn the_user_data_stays_free_for_another_crate() {
    // (gldf-rs-lisp keeps its product there)
    let mut i = Interpreter::new();
    i.user_data = Box::new(42_u32);
    let s = register(&mut i);
    state(&s).ldt = Some(Eulumdat::parse(ROAD).unwrap());
    assert!(matches!(run(&mut i, "(LDT-FLUX)"), Expr::Real(_)));
    assert_eq!(i.user_data.downcast_ref::<u32>(), Some(&42));
}

#[test]
fn without_a_luminaire_it_says_so() {
    let (mut i, _) = create_interpreter();
    assert!(run(&mut i, "(LDT-FLUX)").is_nil());
    assert!(i.take_output().contains("no luminaire"));
    assert_eq!(function_names().len(), function_help().len());
}
