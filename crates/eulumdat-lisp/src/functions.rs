//! The foreign functions, in upper case as in bimifc-lisp and gldf-rs-lisp
//! (AutoLISP finds symbols in any case). A function that cannot do its work
//! says why in the output and returns `nil`.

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

pub(crate) fn register_all(interp: &mut Interpreter) {
    interp.register_fn("LDT-LOAD", ldt_load);
    interp.register_fn("LDT-PARSE", ldt_parse);
    interp.register_fn("LDT-NAME", |c, _| text(c, |l| l.luminaire_name.clone()));
    interp.register_fn("LDT-MANUFACTURER", |c, _| {
        text(c, |l| l.identification.clone())
    });
    interp.register_fn("LDT-NUMBER", |c, _| text(c, |l| l.luminaire_number.clone()));
    interp.register_fn("LDT-FLUX", |c, _| real(c, Eulumdat::luminous_flux));
    interp.register_fn("LDT-WATTS", |c, _| {
        real(c, |l| {
            l.lamp_sets.iter().map(|s| s.wattage_with_ballast).sum()
        })
    });
    interp.register_fn("LDT-LOR", |c, _| real(c, |l| l.light_output_ratio));
    interp.register_fn("LDT-DFF", |c, _| real(c, |l| l.downward_flux_fraction));
    interp.register_fn("LDT-MAX", |c, _| real(c, Eulumdat::max_intensity));
    interp.register_fn("LDT-INTENSITY", ldt_intensity);
    interp.register_fn("LDT-BEAM", |c, _| {
        maybe_real(c, PhotometricCalculations::beam_angle)
    });
    interp.register_fn("LDT-FIELD", |c, _| {
        maybe_real(c, PhotometricCalculations::field_angle)
    });
    interp.register_fn("LDT-C-ANGLES", |c, _| reals(c, |l| l.c_angles.clone()));
    interp.register_fn("LDT-G-ANGLES", |c, _| reals(c, |l| l.g_angles.clone()));
    interp.register_fn("LDT-INFO", ldt_info);
    interp.register_fn("LDT-SET-NAME", |c, a| {
        set_text(c, a, "LDT-SET-NAME", |l, v| l.luminaire_name = v)
    });
    interp.register_fn("LDT-SET-MANUFACTURER", |c, a| {
        set_text(c, a, "LDT-SET-MANUFACTURER", |l, v| l.identification = v)
    });
    interp.register_fn("LDT-SET-FLUX", ldt_set_flux);
    interp.register_fn("LDT-SCALE", ldt_scale);
    interp.register_fn("LDT-TEXT", |c, _| text(c, Eulumdat::to_ldt));
    interp.register_fn("LDT-IES", |c, _| text(c, IesExporter::export));
    interp.register_fn("LDT-SAVE", ldt_save);
    interp.register_fn("APP-SHOW", app_show);
    interp.register_fn("CAMERA-SET", |c, a| camera(c, a, false));
    interp.register_fn("CAMERA-ANIMATE", |c, a| camera(c, a, true));
    interp.register_fn("SLEEP", |c, a| match number(a.first()) {
        Some(ms) => command(
            c,
            AppCommand::Sleep {
                duration_ms: ms.max(0.0),
            },
        ),
        None => fail(c, "(SLEEP milliseconds)".into()),
    });
}

// ------------------------------------------------------------- helpers

fn state_mut<'a>(ctx: &'a mut ForeignContext<'_>) -> Option<&'a mut EulumdatState> {
    ctx.user_data.downcast_mut::<EulumdatState>()
}

/// Say why in the output; `nil`.
fn fail(ctx: &mut ForeignContext, text: String) -> Expr {
    ctx.output.push(format!("{text}\n"));
    Expr::Nil
}

/// The luminaire, or the reason there is none.
fn with_ldt<R>(ctx: &mut ForeignContext, f: impl FnOnce(&Eulumdat) -> R) -> Result<R, Expr> {
    match state_mut(ctx).and_then(|s| s.ldt.as_ref()) {
        Some(l) => Ok(f(l)),
        None => Err(fail(
            ctx,
            "no luminaire: (LDT-LOAD \"file.ldt\") or (LDT-PARSE text) first".into(),
        )),
    }
}

fn text(ctx: &mut ForeignContext, f: impl FnOnce(&Eulumdat) -> String) -> Expr {
    with_ldt(ctx, |l| Expr::String(f(l))).unwrap_or_else(|e| e)
}

fn real(ctx: &mut ForeignContext, f: impl FnOnce(&Eulumdat) -> f64) -> Expr {
    with_ldt(ctx, |l| Expr::Real(f(l))).unwrap_or_else(|e| e)
}

fn maybe_real(ctx: &mut ForeignContext, f: impl FnOnce(&Eulumdat) -> Option<f64>) -> Expr {
    with_ldt(ctx, |l| f(l).map_or(Expr::Nil, Expr::Real)).unwrap_or_else(|e| e)
}

fn reals(ctx: &mut ForeignContext, f: impl FnOnce(&Eulumdat) -> Vec<f64>) -> Expr {
    with_ldt(ctx, |l| {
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
fn change(ctx: &mut ForeignContext, f: impl FnOnce(&mut Eulumdat)) -> Expr {
    match state_mut(ctx) {
        Some(EulumdatState {
            ldt: Some(l),
            changed,
            ..
        }) => {
            f(l);
            *changed = true;
            Expr::T
        }
        _ => fail(ctx, "no luminaire to change".into()),
    }
}

fn command(ctx: &mut ForeignContext, c: AppCommand) -> Expr {
    match state_mut(ctx) {
        Some(s) => {
            s.commands.push(c);
            Expr::T
        }
        None => Expr::Nil,
    }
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

fn take(ctx: &mut ForeignContext, ldt: Eulumdat, name: String) -> Expr {
    let Some(s) = state_mut(ctx) else {
        return Expr::Nil;
    };
    s.ldt = Some(ldt);
    s.name = name;
    s.changed = true;
    Expr::T
}

// ----------------------------------------------------------- functions

fn ldt_load(ctx: &mut ForeignContext, args: &[Expr]) -> Expr {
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
            take(ctx, l, name)
        }
        Err(e) => fail(ctx, format!("(LDT-LOAD {path:?}): {e}")),
    }
}

fn ldt_parse(ctx: &mut ForeignContext, args: &[Expr]) -> Expr {
    let Some(text) = string(args.first()) else {
        return fail(ctx, "(LDT-PARSE text [name])".into());
    };
    let name = string(args.get(1)).unwrap_or_else(|| "script.ldt".into());
    match parse(&text) {
        Ok(l) => take(ctx, l, name),
        Err(e) => fail(ctx, format!("(LDT-PARSE): {e}")),
    }
}

fn ldt_intensity(ctx: &mut ForeignContext, args: &[Expr]) -> Expr {
    let (Some(c), Some(g)) = (number(args.first()), number(args.get(1))) else {
        return fail(ctx, "(LDT-INTENSITY c gamma)".into());
    };
    real(ctx, |l| l.sample(c, g))
}

fn ldt_info(ctx: &mut ForeignContext, _args: &[Expr]) -> Expr {
    with_ldt(ctx, |l| {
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
    ctx: &mut ForeignContext,
    args: &[Expr],
    name: &str,
    f: impl FnOnce(&mut Eulumdat, String),
) -> Expr {
    let Some(v) = string(args.first()) else {
        return fail(ctx, format!("({name} \"text\")"));
    };
    change(ctx, |l| f(l, v))
}

fn ldt_set_flux(ctx: &mut ForeignContext, args: &[Expr]) -> Expr {
    let Some(lm) = number(args.first()).filter(|v| *v >= 0.0) else {
        return fail(ctx, "(LDT-SET-FLUX lumens)".into());
    };
    change(ctx, |l| {
        if let Some(set) = l.lamp_sets.first_mut() {
            set.total_luminous_flux = lm;
        }
    })
}

fn ldt_scale(ctx: &mut ForeignContext, args: &[Expr]) -> Expr {
    let Some(k) = number(args.first()).filter(|v| v.is_finite() && *v >= 0.0) else {
        return fail(ctx, "(LDT-SCALE factor)".into());
    };
    change(ctx, |l| {
        for row in &mut l.intensities {
            for v in row {
                *v *= k;
            }
        }
    })
}

fn ldt_save(ctx: &mut ForeignContext, args: &[Expr]) -> Expr {
    let Some(name) = string(args.first()) else {
        return fail(ctx, "(LDT-SAVE \"name.ldt\")".into());
    };
    let ies = name.to_lowercase().ends_with(".ies");
    let text = match with_ldt(ctx, |l| {
        if ies {
            IesExporter::export(l)
        } else {
            l.to_ldt()
        }
    }) {
        Ok(t) => t,
        Err(e) => return e,
    };
    command(ctx, AppCommand::Save { name, text })
}

fn app_show(ctx: &mut ForeignContext, args: &[Expr]) -> Expr {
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
    command(ctx, AppCommand::Show { route, link })
}

fn camera(ctx: &mut ForeignContext, args: &[Expr], animate: bool) -> Expr {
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
    command(ctx, c)
}
