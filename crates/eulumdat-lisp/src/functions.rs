//! The foreign functions, in upper case as in bimifc-lisp and gldf-rs-lisp
//! (AutoLISP finds symbols in any case). A function that cannot do its work
//! says why in the output and returns `nil`.
//!
//! Each function reaches its [`EulumdatState`] through what it captured
//! (a [`Shared`]), not through the interpreter's user data: that one slot
//! stays free for another domain crate's state (gldf-rs-lisp's), so one
//! interpreter can carry both sets of functions.

use super::*;

/// Every function with one line on what it does.
pub(crate) const NAMES: [(&str, &str); 27] = [
    (
        "LDT-LOAD",
        "(LDT-LOAD \"file.ldt\") reads an LDT or IES file (native apps)",
    ),
    ("LDT-PARSE", "(LDT-PARSE text [name]) reads LDT or IES text"),
    ("LDT-NAME", "(LDT-NAME) the luminaire's name"),
    ("LDT-MANUFACTURER", "(LDT-MANUFACTURER) who made it"),
    ("LDT-NUMBER", "(LDT-NUMBER) its article number"),
    ("LDT-FLUX", "(LDT-FLUX) the lamps' luminous flux, lm"),
    ("LDT-WATTS", "(LDT-WATTS) the power, W"),
    ("LDT-LOR", "(LDT-LOR) the light output ratio, %"),
    ("LDT-DFF", "(LDT-DFF) the downward flux fraction, %"),
    ("LDT-MAX", "(LDT-MAX) the highest intensity, cd/klm"),
    (
        "LDT-INTENSITY",
        "(LDT-INTENSITY c gamma) the intensity there, cd/klm",
    ),
    ("LDT-BEAM", "(LDT-BEAM) the beam angle (50 %), degrees"),
    ("LDT-FIELD", "(LDT-FIELD) the field angle (10 %), degrees"),
    ("LDT-C-ANGLES", "(LDT-C-ANGLES) the C-planes, degrees"),
    ("LDT-G-ANGLES", "(LDT-G-ANGLES) the gamma angles, degrees"),
    ("LDT-INFO", "(LDT-INFO) a list of (key value) pairs"),
    ("LDT-SET-NAME", "(LDT-SET-NAME \"name\")"),
    ("LDT-SET-MANUFACTURER", "(LDT-SET-MANUFACTURER \"maker\")"),
    (
        "LDT-SET-FLUX",
        "(LDT-SET-FLUX lm) the first lamp set's flux",
    ),
    ("LDT-SCALE", "(LDT-SCALE k) every intensity times k"),
    ("LDT-TEXT", "(LDT-TEXT) the luminaire as EULUMDAT text"),
    ("LDT-IES", "(LDT-IES) the luminaire as IES LM-63 text"),
    (
        "LDT-SAVE",
        "(LDT-SAVE \"name.ldt\") or .ies: the app saves the file",
    ),
    (
        "APP-SHOW",
        "(APP-SHOW \"diagrams\" [key value …]) shows a tool",
    ),
    (
        "CAMERA-SET",
        "(CAMERA-SET ex ey ez tx ty tz) the 3D view's camera, m",
    ),
    (
        "CAMERA-ANIMATE",
        "(CAMERA-ANIMATE ex ey ez tx ty tz ms) moves it there",
    ),
    ("SLEEP", "(SLEEP ms) waits before the next command"),
];

/// A function of this crate: its state, the interpreter's context, the
/// arguments.
type Function = fn(&mut EulumdatState, &mut ForeignContext, &[Expr]) -> Expr;

pub(crate) fn register_all(interp: &mut Interpreter, state: &Shared) {
    let functions: [(&str, Function); 27] = [
        ("LDT-LOAD", ldt_load),
        ("LDT-PARSE", ldt_parse),
        ("LDT-NAME", |s, c, _| {
            text(s, c, |l| l.luminaire_name.clone())
        }),
        ("LDT-MANUFACTURER", |s, c, _| {
            text(s, c, |l| l.identification.clone())
        }),
        ("LDT-NUMBER", |s, c, _| {
            text(s, c, |l| l.luminaire_number.clone())
        }),
        ("LDT-FLUX", |s, c, _| real(s, c, Eulumdat::luminous_flux)),
        ("LDT-WATTS", |s, c, _| {
            real(s, c, |l| {
                l.lamp_sets.iter().map(|s| s.wattage_with_ballast).sum()
            })
        }),
        ("LDT-LOR", |s, c, _| real(s, c, |l| l.light_output_ratio)),
        ("LDT-DFF", |s, c, _| {
            real(s, c, |l| l.downward_flux_fraction)
        }),
        ("LDT-MAX", |s, c, _| real(s, c, Eulumdat::max_intensity)),
        ("LDT-INTENSITY", ldt_intensity),
        ("LDT-BEAM", |s, c, _| {
            maybe_real(s, c, PhotometricCalculations::beam_angle)
        }),
        ("LDT-FIELD", |s, c, _| {
            maybe_real(s, c, PhotometricCalculations::field_angle)
        }),
        ("LDT-C-ANGLES", |s, c, _| {
            reals(s, c, |l| l.c_angles.clone())
        }),
        ("LDT-G-ANGLES", |s, c, _| {
            reals(s, c, |l| l.g_angles.clone())
        }),
        ("LDT-INFO", ldt_info),
        ("LDT-SET-NAME", |s, c, a| {
            set_text(s, c, a, "LDT-SET-NAME", |l, v| l.luminaire_name = v)
        }),
        ("LDT-SET-MANUFACTURER", |s, c, a| {
            set_text(s, c, a, "LDT-SET-MANUFACTURER", |l, v| l.identification = v)
        }),
        ("LDT-SET-FLUX", ldt_set_flux),
        ("LDT-SCALE", ldt_scale),
        ("LDT-TEXT", |s, c, _| text(s, c, Eulumdat::to_ldt)),
        ("LDT-IES", |s, c, _| text(s, c, IesExporter::export)),
        ("LDT-SAVE", ldt_save),
        ("APP-SHOW", app_show),
        ("CAMERA-SET", |s, c, a| camera(s, c, a, false)),
        ("CAMERA-ANIMATE", |s, c, a| camera(s, c, a, true)),
        ("SLEEP", |s, c, a| match number(a.first()) {
            Some(ms) => command(
                s,
                AppCommand::Sleep {
                    duration_ms: ms.max(0.0),
                },
            ),
            None => fail(c, "(SLEEP milliseconds)".into()),
        }),
    ];
    for (name, f) in functions {
        let state = state.clone();
        interp.register_fn(name, move |ctx, args| {
            // (a function never runs the interpreter: the lock is not taken
            // twice)
            let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
            f(&mut s, ctx, args)
        });
    }
}

// ------------------------------------------------------------- helpers

/// Say why in the output; `nil`.
fn fail(ctx: &mut ForeignContext, text: String) -> Expr {
    ctx.output.push(format!("{text}\n"));
    Expr::Nil
}

/// The luminaire, or the reason there is none.
fn with_ldt<R>(
    s: &EulumdatState,
    ctx: &mut ForeignContext,
    f: impl FnOnce(&Eulumdat) -> R,
) -> Result<R, Expr> {
    match &s.ldt {
        Some(l) => Ok(f(l)),
        None => Err(fail(
            ctx,
            "no luminaire: (LDT-LOAD \"file.ldt\") or (LDT-PARSE text) first".into(),
        )),
    }
}

fn text(s: &EulumdatState, ctx: &mut ForeignContext, f: impl FnOnce(&Eulumdat) -> String) -> Expr {
    with_ldt(s, ctx, |l| Expr::String(f(l))).unwrap_or_else(|e| e)
}

fn real(s: &EulumdatState, ctx: &mut ForeignContext, f: impl FnOnce(&Eulumdat) -> f64) -> Expr {
    with_ldt(s, ctx, |l| Expr::Real(f(l))).unwrap_or_else(|e| e)
}

fn maybe_real(
    s: &EulumdatState,
    ctx: &mut ForeignContext,
    f: impl FnOnce(&Eulumdat) -> Option<f64>,
) -> Expr {
    with_ldt(s, ctx, |l| f(l).map_or(Expr::Nil, Expr::Real)).unwrap_or_else(|e| e)
}

fn reals(
    s: &EulumdatState,
    ctx: &mut ForeignContext,
    f: impl FnOnce(&Eulumdat) -> Vec<f64>,
) -> Expr {
    with_ldt(s, ctx, |l| {
        Expr::list(f(l).into_iter().map(Expr::Real).collect())
    })
    .unwrap_or_else(|e| e)
}

/// A number argument (an integer or a real).
fn number(e: Option<&Expr>) -> Option<f64> {
    match e? {
        Expr::Integer(i) => Some(f64::from(*i)),
        Expr::Real(r) => Some(*r),
        _ => None,
    }
}

/// A text argument (a string or a symbol's name).
fn string(e: Option<&Expr>) -> Option<String> {
    match e? {
        Expr::String(s) => Some(s.clone()),
        Expr::Symbol(s) => Some(s.name()),
        _ => None,
    }
}

/// Change the luminaire; the host takes it over afterwards.
fn change(s: &mut EulumdatState, ctx: &mut ForeignContext, f: impl FnOnce(&mut Eulumdat)) -> Expr {
    match s.ldt.as_mut() {
        Some(l) => {
            f(l);
            s.changed = true;
            Expr::T
        }
        None => fail(ctx, "no luminaire to change".into()),
    }
}

fn command(s: &mut EulumdatState, c: AppCommand) -> Expr {
    s.commands.push(c);
    Expr::T
}

/// LDT or IES text as a luminaire.
fn parse(text: &str) -> Result<Eulumdat, String> {
    let start = text.trim_start_matches('\u{feff}').trim_start();
    if start.starts_with("IESNA") || start.starts_with("IES:") {
        IesParser::parse(text).map_err(|e| e.to_string())
    } else {
        Eulumdat::parse(text).map_err(|e| e.to_string())
    }
}

fn take(s: &mut EulumdatState, ldt: Eulumdat, name: String) -> Expr {
    s.ldt = Some(ldt);
    s.name = name;
    s.changed = true;
    Expr::T
}

// ----------------------------------------------------------- functions

fn ldt_load(s: &mut EulumdatState, ctx: &mut ForeignContext, args: &[Expr]) -> Expr {
    let Some(path) = string(args.first()) else {
        return fail(ctx, "(LDT-LOAD \"file.ldt\")".into());
    };
    let text = match std::fs::read(&path) {
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(e) => return fail(ctx, format!("(LDT-LOAD {path:?}): {e}")),
    };
    match parse(&text) {
        Ok(l) => {
            let name = path.rsplit(['/', '\\']).next().unwrap_or(&path).to_string();
            take(s, l, name)
        }
        Err(e) => fail(ctx, format!("(LDT-LOAD {path:?}): {e}")),
    }
}

fn ldt_parse(s: &mut EulumdatState, ctx: &mut ForeignContext, args: &[Expr]) -> Expr {
    let Some(text) = string(args.first()) else {
        return fail(ctx, "(LDT-PARSE text [name])".into());
    };
    let name = string(args.get(1)).unwrap_or_else(|| "script.ldt".into());
    match parse(&text) {
        Ok(l) => take(s, l, name),
        Err(e) => fail(ctx, format!("(LDT-PARSE): {e}")),
    }
}

fn ldt_intensity(s: &mut EulumdatState, ctx: &mut ForeignContext, args: &[Expr]) -> Expr {
    let (Some(c), Some(g)) = (number(args.first()), number(args.get(1))) else {
        return fail(ctx, "(LDT-INTENSITY c gamma)".into());
    };
    real(s, ctx, |l| l.sample(c, g))
}

fn ldt_info(s: &mut EulumdatState, ctx: &mut ForeignContext, _args: &[Expr]) -> Expr {
    with_ldt(s, ctx, |l| {
        let pair = |k: &str, v: Expr| Expr::list(vec![Expr::String(k.into()), v]);
        Expr::list(vec![
            pair("name", Expr::String(l.luminaire_name.clone())),
            pair("manufacturer", Expr::String(l.identification.clone())),
            pair("flux", Expr::Real(l.luminous_flux())),
            pair("lor", Expr::Real(l.light_output_ratio)),
            pair("dff", Expr::Real(l.downward_flux_fraction)),
            pair("max", Expr::Real(l.max_intensity())),
            pair("c-planes", Expr::Integer(l.c_angles.len() as i32)),
            pair("gamma-angles", Expr::Integer(l.g_angles.len() as i32)),
            pair(
                "beam",
                PhotometricCalculations::beam_angle(l).map_or(Expr::Nil, Expr::Real),
            ),
        ])
    })
    .unwrap_or_else(|e| e)
}

fn set_text(
    s: &mut EulumdatState,
    ctx: &mut ForeignContext,
    args: &[Expr],
    name: &str,
    f: impl FnOnce(&mut Eulumdat, String),
) -> Expr {
    let Some(v) = string(args.first()) else {
        return fail(ctx, format!("({name} \"text\")"));
    };
    change(s, ctx, |l| f(l, v))
}

fn ldt_set_flux(s: &mut EulumdatState, ctx: &mut ForeignContext, args: &[Expr]) -> Expr {
    let Some(lm) = number(args.first()).filter(|v| *v >= 0.0) else {
        return fail(ctx, "(LDT-SET-FLUX lumens)".into());
    };
    change(s, ctx, |l| {
        if let Some(set) = l.lamp_sets.first_mut() {
            set.total_luminous_flux = lm;
        }
    })
}

fn ldt_scale(s: &mut EulumdatState, ctx: &mut ForeignContext, args: &[Expr]) -> Expr {
    let Some(k) = number(args.first()).filter(|v| v.is_finite() && *v >= 0.0) else {
        return fail(ctx, "(LDT-SCALE factor)".into());
    };
    change(s, ctx, |l| {
        for row in &mut l.intensities {
            for v in row {
                *v *= k;
            }
        }
    })
}

fn ldt_save(s: &mut EulumdatState, ctx: &mut ForeignContext, args: &[Expr]) -> Expr {
    let Some(name) = string(args.first()) else {
        return fail(ctx, "(LDT-SAVE \"name.ldt\")".into());
    };
    let ies = name.to_lowercase().ends_with(".ies");
    let text = match with_ldt(s, ctx, |l| {
        if ies {
            IesExporter::export(l)
        } else {
            l.to_ldt()
        }
    }) {
        Ok(t) => t,
        Err(e) => return e,
    };
    command(s, AppCommand::Save { name, text })
}

fn app_show(s: &mut EulumdatState, ctx: &mut ForeignContext, args: &[Expr]) -> Expr {
    let Some(route) = string(args.first()) else {
        return fail(ctx, "(APP-SHOW \"route\" [key value …])".into());
    };
    let rest: Vec<String> = args[1..]
        .iter()
        .map(|e| match e {
            Expr::Integer(i) => i.to_string(),
            Expr::Real(r) => r.to_string(),
            other => string(Some(other)).unwrap_or_default(),
        })
        .collect();
    let link = rest
        .chunks(2)
        .filter(|p| p.len() == 2)
        .map(|p| (p[0].clone(), p[1].clone()))
        .collect();
    command(s, AppCommand::Show { route, link })
}

fn camera(s: &mut EulumdatState, ctx: &mut ForeignContext, args: &[Expr], animate: bool) -> Expr {
    let v: Vec<f64> = args.iter().filter_map(|e| number(Some(e))).collect();
    let need = if animate { 7 } else { 6 };
    if v.len() < need {
        let name = if animate {
            "(CAMERA-ANIMATE ex ey ez tx ty tz ms)"
        } else {
            "(CAMERA-SET ex ey ez tx ty tz)"
        };
        return fail(ctx, name.into());
    }
    let (eye, target) = ([v[0], v[1], v[2]], [v[3], v[4], v[5]]);
    let c = if animate {
        AppCommand::CameraAnimate {
            eye,
            target,
            duration_ms: v[6].max(0.0),
        }
    } else {
        AppCommand::CameraSet { eye, target }
    };
    command(s, c)
}
