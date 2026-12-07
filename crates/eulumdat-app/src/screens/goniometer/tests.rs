//! The goniometer driven like a renderer drives it: a trace in batches,
//! paused and taken up again, a cover, the luminaire's spectrum, a ray file
//! in the luminaire's place, a shell's GPU, the link.

use crate::app::CandelabraExt;
use std::collections::VecDeque;
use std::sync::Mutex;

use eulumdat::PhotometricCalculations;

use super::*;
use crate::app::AppCtx;
use crate::screens::luminaire::SAMPLES;
use crate::ui::node::{ChoiceProps, Kind, ProgressProps, TableProps, ValueProps};
use crate::ui::{EventKind, Runner, Session, UiEvent, Value};

fn app_with(id: &str) -> AppCtx {
    let app = AppCtx::new();
    app.set_luminaire(sample(id).unwrap());
    app
}

fn open_in(app: &AppCtx, link: &[(&str, &str)]) -> Session<Goniometer> {
    let link: LinkPairs = link
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let mut s: Session<Goniometer> = Session::open(Env::new("en").in_app(app), &link);
    // small batches: the result is seen growing, also in a test
    s.update(|m, _| m.batch = Some(2_500));
    s
}

fn has(s: &Session<Goniometer>, id: &str) -> bool {
    s.table().get(id).is_some()
}

fn fact(s: &Session<Goniometer>, id: &str, key: &str) -> String {
    s.table()
        .get(id)
        .unwrap_or_else(|| panic!("{id}"))
        .facts
        .get(key)
        .cloned()
        .unwrap_or_default()
}

fn title(s: &Session<Goniometer>) -> String {
    match &s.table().get(crate::ui::ROOT).expect("the screen").kind {
        Kind::Screen(p) => p.title.clone(),
        _ => panic!("a screen"),
    }
}

fn text_of(s: &Session<Goniometer>, id: &str) -> String {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Label(l) => l.text.clone(),
        Kind::Value(ValueProps { text, .. }) => text.clone(),
        Kind::Notice(n) => n.text.clone(),
        Kind::Progress(ProgressProps { text, .. }) => text.clone(),
        Kind::Button(b) => b.title.clone(),
        _ => panic!("{id}: no text"),
    }
}

fn options(s: &Session<Goniometer>, id: &str) -> (String, Vec<String>) {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Choice(ChoiceProps { options, value, .. }) => (
            value.clone(),
            options.iter().map(|o| o.key.clone()).collect(),
        ),
        _ => panic!("{id}: a choice"),
    }
}

fn table(s: &Session<Goniometer>, id: &str) -> TableProps {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Table(t) => t.clone(),
        _ => panic!("{id}: a table"),
    }
}

fn choose(s: &mut Session<Goniometer>, node: &str, key: &str) {
    s.dispatch(UiEvent::change(node, Value::Text(key.into())));
}

/// Let the trace run to its end.
fn finish(s: &mut Session<Goniometer>) {
    for _ in 0..10_000 {
        if !s.working() && !s.model().running {
            return;
        }
        s.poll();
    }
    panic!("the trace does not end");
}

fn flux(ldt: &Eulumdat) -> f64 {
    PhotometricCalculations::calculated_luminous_flux(ldt)
}

/// A two-colour ray file (our own numbers): blue rays within 25° of the
/// axis, amber ones between 40° and 70°, from a 2 × 2 mm emitter.
fn ray_file(n: usize) -> Vec<u8> {
    use eulumdat_tm25::{to_bytes, Header, KnownDataFlags, Ray, SpectralId};
    let mut flags = KnownDataFlags::radiometric();
    flags.wavelength = true;
    let mut h = Header::new(flags);
    h.spectral_id = SpectralId::PerRayWavelength;
    h.min_wavelength_nm = Some(450.0);
    h.max_wavelength_nm = Some(595.0);
    h.text.raw[0] = "two-colour test emitter (synthetic)".into();
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut rays = Vec::with_capacity(n);
    for i in 0..n {
        let blue = i % 2 == 0;
        let (g_lo, g_hi): (f64, f64) = if blue { (0.0, 25.0) } else { (40.0, 70.0) };
        let (c_lo, c_hi) = (g_lo.to_radians().cos(), g_hi.to_radians().cos());
        let cos_g = c_lo + (c_hi - c_lo) * next();
        let sin_g = (1.0 - cos_g * cos_g).max(0.0).sqrt();
        let phi = 2.0 * std::f64::consts::PI * next();
        let (x, y) = (next() * 2.0 - 1.0, next() * 2.0 - 1.0);
        let mut r = Ray::new(
            [x as f32, y as f32, 0.0],
            [
                (sin_g * phi.cos()) as f32,
                (sin_g * phi.sin()) as f32,
                cos_g as f32,
            ],
        )
        .with_wavelength(if blue { 450.0 } else { 595.0 });
        r.radiant_flux_w = Some(1e-4);
        rays.push(r);
    }
    h.radiant_flux_w = (n as f64 * 1e-4) as f32;
    to_bytes(&h, &rays).expect("a ray file")
}

#[test]
fn a_bare_luminaire_comes_out_as_it_went_in() {
    let app = app_with("fluorescent-luminaire");
    let mut s = open_in(&app, &[]);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    // nothing traced yet
    assert_eq!(text_of(&s, "trace"), "Trace");
    assert!(has(&s, "original/picture") && has(&s, "simulated/none"));
    assert!(!has(&s, "simulated/picture") && !has(&s, "spectral"));
    assert_eq!(text_of(&s, "stats/detected"), "–");
    assert_eq!(text_of(&s, "source/name"), "fluorescent_luminaire.ldt");
    // (no spectrum with this luminaire: the trace has no colour)
    assert!(has(&s, "source/no_spectrum") && !has(&s, "source/use_spectrum"));
    // no GPU of the shell's: no choice of an engine, no picture of a room
    assert!(!has(&s, "engine"));
    assert!(!options(&s, "diagram").1.contains(&"render".to_string()));

    choose(&mut s, "photons", "10000");
    assert_eq!(s.model().target, 10_000);
    s.dispatch(UiEvent::press("trace"));
    finish(&mut s);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    let m = s.model();
    let traced = m.traced().expect("a result");
    assert_eq!(
        (traced.photons, m.done(), m.running),
        (10_000, 10_000, false)
    );
    // every photon of a bare luminaire reaches the detector
    assert!(
        (traced.transmitted - 1.0).abs() < 1e-9,
        "{}",
        traced.transmitted
    );
    assert!(traced.spectral.is_none());
    // and the luminaire that comes out is the one that went in
    let source = m.source().unwrap();
    let ratio = flux(&traced.ldt) / flux(&source);
    assert!((ratio - 1.0).abs() < 0.03, "{ratio}");
    assert_eq!(fact(&s, "progress", "done"), "10000");
    assert_eq!(text_of(&s, "progress"), "10,000 / 10,000");
    assert_eq!(text_of(&s, "stats/detected"), "100.0 %");
    assert_eq!(text_of(&s, "stats/absorbed"), "0.0 %");
    assert!(has(&s, "simulated/picture") && !has(&s, "simulated/none"));
    // both pictures are drawn, on one scale
    for id in ["original/picture", "simulated/picture"] {
        match s.resource(id) {
            Some(Resource::Text { mime, text }) => {
                assert_eq!(mime, "image/svg+xml");
                assert!(text.contains("<svg") && text.len() > 1_000, "{id}");
            }
            _ => panic!("{id}: a picture"),
        }
    }
    // the traced file
    s.dispatch(UiEvent::press("export"));
    assert_eq!(
        s.take_effects(),
        vec![Effect::SaveFile {
            name: "goniosim-export.ldt".into(),
            mime: "application/octet-stream".into(),
            resource: "ldt".into(),
        }]
    );
    match s.resource("ldt") {
        Some(Resource::Text { text, .. }) => {
            let read = Eulumdat::parse(&text).expect("an LDT");
            assert!((flux(&read) / flux(&source) - 1.0).abs() < 0.03);
        }
        _ => panic!("the traced file"),
    }
    // done: the button starts another trace
    assert_eq!(text_of(&s, "trace"), "Trace");
    s.dispatch(UiEvent::press("reset"));
    assert!(s.model().traced().is_none() && has(&s, "simulated/none"));
}

#[test]
fn paused_and_taken_up_again() {
    let app = app_with("fluorescent-luminaire");
    let mut s = open_in(&app, &[]);
    // work that waits until the test runs it, batch by batch
    type Work = Box<dyn FnOnce() + Send>;
    let waiting: Arc<Mutex<VecDeque<Work>>> = Arc::default();
    s.set_runner(Runner::new(
        {
            let waiting = waiting.clone();
            move |work| waiting.lock().unwrap().push_back(work)
        },
        || {},
    ));
    let step = |s: &mut Session<Goniometer>| {
        let work = waiting.lock().unwrap().pop_front();
        match work {
            Some(work) => {
                work();
                s.poll();
                true
            }
            None => false,
        }
    };
    choose(&mut s, "photons", "10000");
    s.dispatch(UiEvent::press("trace"));
    assert!(s.model().running && s.working());
    assert_eq!(text_of(&s, "trace"), "Pause");
    assert!(step(&mut s));
    assert_eq!(s.model().done(), 2_500);
    assert_eq!(fact(&s, "simulated", "photons"), "2500");
    // paused: the batch at work is finished, no further one is started
    s.dispatch(UiEvent::press("trace"));
    assert!(!s.model().running);
    assert!(step(&mut s));
    assert_eq!(s.model().done(), 5_000);
    assert!(!step(&mut s) && !s.working());
    assert_eq!(text_of(&s, "trace"), "Resume");
    // more photons are asked for meanwhile: the same trace goes on
    choose(&mut s, "photons", "50000");
    choose(&mut s, "photons", "10000");
    s.dispatch(UiEvent::press("trace"));
    assert!(step(&mut s) && step(&mut s));
    assert_eq!((s.model().done(), s.model().running), (10_000, false));
    assert!(!step(&mut s));
    // a reset while a batch is at work: what it brings is dropped
    s.dispatch(UiEvent::press("trace"));
    assert!(s.model().running && s.model().done() == 0);
    s.dispatch(UiEvent::press("reset"));
    assert!(step(&mut s));
    assert!(s.model().traced().is_none() && !s.model().running);
    assert_eq!(s.model().done(), 0);
    // another cover while a batch is at work: a new trace starts cleanly
    s.dispatch(UiEvent::press("trace"));
    choose(&mut s, "cover/material", "clear-pmma");
    assert!(!s.model().running);
    s.dispatch(UiEvent::press("trace"));
    while step(&mut s) {}
    let m = s.model();
    assert_eq!(m.done(), 10_000);
    // (clear PMMA: 92 % at normal incidence, less at grazing angles; the
    // fluorescent luminaire sends part of its light upwards, past the cover)
    let through = m.traced().unwrap().transmitted;
    assert!(through > 0.6 && through < 0.97, "{through}");
}

#[test]
fn a_cover_takes_light() {
    let app = app_with("demo-led-3000k");
    let mut s = open_in(&app, &[("cover", "opal-pmma"), ("photons", "10000")]);
    assert_eq!(s.model().cover, CoverPreset::OpalPmma);
    assert_eq!(options(&s, "cover/material").0, "opal-pmma");
    // (the trace has the luminaire's spectrum unless it is switched off)
    assert!(has(&s, "source/use_spectrum"));
    s.dispatch(UiEvent::change("source/use_spectrum", Value::Bool(false)));
    assert!(!s.model().spectral_trace());
    s.dispatch(UiEvent::press("trace"));
    finish(&mut s);
    let t = s.model().traced().unwrap().clone();
    // opal PMMA: about half goes through, most of the rest comes back
    assert!(
        t.transmitted > 0.35 && t.transmitted < 0.65,
        "{}",
        t.transmitted
    );
    assert!(t.returned > 0.3, "{}", t.returned);
    assert!(has(&s, "stats/returned"));
    let ratio = flux(&t.ldt) / flux(&s.model().source().unwrap());
    assert!(
        (ratio - t.transmitted).abs() < 0.03,
        "{ratio} {}",
        t.transmitted
    );
    // a value changed by hand: the cover is the user's own, the trace gone
    s.dispatch(UiEvent::change("cover/transmittance", Value::Num(80.0)));
    assert_eq!(s.model().cover, CoverPreset::Custom);
    assert_eq!(options(&s, "cover/material").0, "custom");
    assert!(s.model().traced().is_none());
    let cover = s.model().current_cover().unwrap();
    assert_eq!(cover.material.transmittance_pct, 80.0);
    // (the other values stay the opal's)
    assert_eq!(cover.material.diffusion_pct, s.model().diffusion);
    s.dispatch(UiEvent::press("trace"));
    finish(&mut s);
    let more = s.model().traced().unwrap().transmitted;
    assert!(more > t.transmitted + 0.1, "{more}");
    // out of range: held
    s.dispatch(UiEvent::change("cover/ior", Value::Num(7.0)));
    assert_eq!(s.model().ior, 2.0);
    // no cover: its values are not shown
    choose(&mut s, "cover/material", "none");
    assert!(!has(&s, "cover/reflectance") && !has(&s, "cover/filter"));
    assert!(s.model().current_cover().is_none());
    assert_eq!(s.link(), vec![("photons".to_string(), "10000".to_string())]);
}

#[test]
fn the_luminaires_spectrum_goes_through_the_trace() {
    let app = app_with("demo-led-3000k");
    let mut s = open_in(&app, &[("photons", "50000")]);
    s.update(|m, _| m.batch = Some(25_000));
    assert!(s.model().spectral_trace());
    s.dispatch(UiEvent::press("trace"));
    finish(&mut s);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    let t = s.model().traced().unwrap().clone();
    let sd = t.spectral.clone().expect("a spectral trace");
    assert!((t.transmitted - 1.0).abs() < 1e-6, "{}", t.transmitted);
    // what comes out is the spectrum that went in: the porphyrin dose of
    // the demo LED (0.68 × illuminant A, as the weighting screen has it)
    assert!(has(&s, "spectral/spectra") && has(&s, "spectral/dose/zones"));
    let (curve, curves) = options(&s, "spectral/dose/curve");
    assert_eq!(curve, "builtin:ppix");
    assert!(curves.contains(&"builtin:melanopic".to_string()));
    let ratio: f64 = fact(&s, "spectral/dose/total", "ratio").parse().unwrap();
    assert!((ratio - 0.68).abs() < 0.03, "{ratio}");
    // per zone: a downlight's light is within 90° of the axis
    let zones = table(&s, "spectral/dose/zones");
    assert_eq!(zones.columns.len(), 3);
    assert!(zones.rows.len() >= 5, "{}", zones.rows.len());
    assert!(zones.rows[0].cells[0].starts_with("0–10"));
    // another curve
    choose(&mut s, "spectral/dose/curve", "builtin:melanopic");
    let melanopic: f64 = fact(&s, "spectral/dose/total", "ratio").parse().unwrap();
    assert!((melanopic - ratio).abs() > 0.05, "{melanopic}");
    // the traced luminaire with its traced spectrum: a file …
    s.dispatch(UiEvent::press("spectral/save_traced"));
    assert_eq!(
        s.take_effects(),
        vec![Effect::SaveFile {
            name: "goniosim_simulated.xml".into(),
            mime: "application/xml".into(),
            resource: "spectral/atla".into(),
        }]
    );
    match s.resource("spectral/atla") {
        Some(Resource::Text { text, .. }) => {
            let doc = eulumdat::atla::parse(&text).expect("an ATLA document");
            assert!(doc.emitters[0].spectral_distribution.is_some());
        }
        _ => panic!("the document"),
    }
    // … and the app's luminaire, when it is opened
    s.dispatch(UiEvent::press("spectral/open_traced"));
    let opened = app.luminaire().unwrap();
    assert_eq!(opened.name, "demo_led_3000k_simulated.xml");
    assert!(opened.doc.emitters[0].spectral_distribution.is_some());
    // (another luminaire: the trace starts anew)
    assert!(s.model().traced().is_none());
    assert_eq!(text_of(&s, "source/name"), "demo_led_3000k_simulated.xml");
    drop(sd);

    // a host that opens files its own way is asked instead
    let app = app_with("demo-led-3000k");
    let mut s = open_in(&app, &[("photons", "10000")]);
    s.update(|m, _| m.host_opens = true);
    s.dispatch(UiEvent::press("trace"));
    finish(&mut s);
    s.dispatch(UiEvent::press("spectral/open_traced"));
    match s.take_effects().as_slice() {
        [Effect::Intent { name, arg }] => {
            assert_eq!(name, intent::OPEN_LUMINAIRE);
            assert_eq!(arg["name"], "demo_led_3000k_simulated.xml");
            assert!(arg["text"]
                .as_str()
                .unwrap()
                .contains("SpectralDistribution"));
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(app.luminaire().unwrap().name, "demo_led_3000k.xml");
}

#[test]
fn a_covers_transmittance_curve() {
    let app = app_with("demo-led-3000k");
    let mut s = open_in(&app, &[("cover", "clear-pmma"), ("photons", "10000")]);
    s.dispatch(UiEvent::press("trace"));
    finish(&mut s);
    let clear = s.model().traced().unwrap().transmitted;
    // an amber filter: nothing below 500 nm
    let amber = "380 0\n490 0\n510 90\n600 90\n780 90\n";
    s.dispatch(UiEvent::change("cover/filter", Value::Text(amber.into())));
    assert!(has(&s, "cover/filter_ok") && !has(&s, "cover/filter_error"));
    assert!(text_of(&s, "cover/filter_ok").contains('5'));
    assert!(s.model().traced().is_none() && !has(&s, "cover/filter_unused"));
    assert!(s
        .model()
        .current_cover()
        .unwrap()
        .transmittance_curve
        .is_some());
    s.dispatch(UiEvent::press("trace"));
    finish(&mut s);
    let t = s.model().traced().unwrap().clone();
    let sd = t.spectral.as_ref().expect("a spectral trace");
    let band = |spd: &eulumdat_spectrum::spd::Spd, from: f64, to: f64| -> f64 {
        spd.wavelengths()
            .iter()
            .zip(spd.values())
            .filter(|(w, _)| **w >= from && **w < to)
            .map(|(_, v)| *v)
            .sum()
    };
    // the blue is gone from what comes out, not from what went in
    let (out, sent) = (sd.detected_spd(), sd.emitted_spd());
    assert!(band(&sent, 420.0, 480.0) > 0.0);
    assert!(
        band(&out, 420.0, 480.0) < 0.02 * band(&out, 520.0, 700.0),
        "{} {}",
        band(&out, 420.0, 480.0),
        band(&out, 520.0, 700.0)
    );
    // less light than through the clear cover, but more than the radiant
    // share: the eye sees little of the blue that was taken
    assert!(
        t.transmitted < clear - 0.02 && t.transmitted > 0.5,
        "{} {clear}",
        t.transmitted
    );
    // what cannot be read is said, and nothing is traced with it
    s.dispatch(UiEvent::change(
        "cover/filter",
        Value::Text("380 x\n".into()),
    ));
    assert!(has(&s, "cover/filter_error") && !has(&s, "cover/filter_ok"));
    assert!(s
        .model()
        .current_cover()
        .unwrap()
        .transmittance_curve
        .is_none());

    // a curve acts on wavelengths: a luminaire without a spectrum is traced
    // without colour, and the screen says that it has none
    let app = app_with("fluorescent-luminaire");
    let mut s = open_in(&app, &[("cover", "clear-pmma"), ("photons", "10000")]);
    s.dispatch(UiEvent::change("cover/filter", Value::Text(amber.into())));
    assert!(has(&s, "source/no_spectrum") && has(&s, "cover/filter_unused"));
    assert!(!s.model().carries_wavelengths());
    s.dispatch(UiEvent::press("trace"));
    finish(&mut s);
    assert!(s.model().traced().unwrap().spectral.is_none());
    assert!(!has(&s, "spectral"));
}

#[test]
fn a_ray_file_takes_the_luminaires_place() {
    let app = app_with("fluorescent-luminaire");
    let mut s = open_in(&app, &[("photons", "10000")]);
    s.dispatch(UiEvent::new(
        "source/open",
        EventKind::File {
            token: "t1".into(),
            name: "two_colours.TM25RAY".into(),
            size: 0,
        },
    ));
    assert_eq!(
        s.take_effects(),
        vec![Effect::ReadFile { token: "t1".into() }]
    );
    s.give("file:t1", ray_file(4_000));
    assert_eq!(s.table().problems(), Vec::<String>::new());
    let m = s.model();
    let rays = m.rays.clone().expect("the rays");
    assert_eq!(
        (rays.total, rays.set.len(), rays.radiometric),
        (4_000, 4_000, true)
    );
    assert_eq!(rays.colour, ColourInfo::PerRay(450.0, 595.0));
    assert_eq!(m.source_name(), "two_colours.TM25RAY");
    assert_eq!(fact(&s, "source/rays", "total"), "4000");
    assert_eq!(fact(&s, "source/rays_colour", "coloured"), "true");
    assert!(text_of(&s, "source/rays").contains("4,000"));
    // (the app's luminaire is as it was; the rays can be taken away again)
    assert_eq!(app.luminaire().unwrap().name, "fluorescent_luminaire.ldt");
    assert!(has(&s, "source/no_rays") && !has(&s, "source/use_spectrum"));
    assert!(m.spectral_trace());
    s.dispatch(UiEvent::press("trace"));
    finish(&mut s);
    let t = s.model().traced().unwrap().clone();
    assert_eq!(t.photons, 10_000);
    let sd = t.spectral.expect("the rays' colours");
    // blue on the axis, amber at the side
    let peak_of = |from: f64, to: f64| {
        let bands = sd.bands_between(from, to);
        let (i, _) =
            bands.iter().enumerate().fold(
                (0, 0.0),
                |best, (i, v)| if *v > best.1 { (i, *v) } else { best },
            );
        eulumdat_goniosim::spectral_band_centres()[i]
    };
    assert!(
        (peak_of(0.0, 20.0) - 450.0).abs() <= 5.0,
        "{}",
        peak_of(0.0, 20.0)
    );
    assert!(
        (peak_of(45.0, 65.0) - 595.0).abs() <= 5.0,
        "{}",
        peak_of(45.0, 65.0)
    );
    // a luminaire's file opened here is the app's from then on
    s.dispatch(UiEvent::new(
        "source/open",
        EventKind::File {
            token: "t2".into(),
            name: "road.ldt".into(),
            size: 0,
        },
    ));
    s.take_effects();
    let road = SAMPLES.iter().find(|s| s.0 == "road-luminaire").unwrap().3;
    s.give("file:t2", road.as_bytes().to_vec());
    assert!(s.model().rays.is_none() && s.model().traced().is_none());
    assert_eq!(app.luminaire().unwrap().name, "road.ldt");
    assert_eq!(s.model().source_name(), "road.ldt");
    // one C-plane of a luminaire that is not the same all round
    assert!(has(&s, "one_plane") && !has(&s, "plane"));
    s.dispatch(UiEvent::change("one_plane", Value::Bool(true)));
    assert!(has(&s, "plane"));
    s.dispatch(UiEvent::change("plane", Value::Num(2.0)));
    assert_eq!(s.model().plane, Some(2));
    // what is no ray file is said
    s.dispatch(UiEvent::new(
        "source/open",
        EventKind::File {
            token: "t3".into(),
            name: "broken.ray".into(),
            size: 0,
        },
    ));
    s.take_effects();
    s.give("file:t3", b"no rays in here".to_vec());
    assert!(has(&s, "source/source_error"));
    assert!(text_of(&s, "source/source_error").contains("broken.ray"));
}

#[test]
fn a_shells_gpu_is_asked_and_answers() {
    let app = app_with("fluorescent-luminaire");
    let env = Env::new("en").in_app(&app).with_caps(&[CAP_GPU_TRACER]);
    let mut s: Session<Goniometer> = Session::open(env, &Vec::new());
    s.update(|m, _| m.batch = Some(2_500));
    assert!(has(&s, "engine"));
    assert!(options(&s, "diagram").1.contains(&"render".to_string()));
    choose(&mut s, "photons", "10000");
    choose(&mut s, "engine", "gpu");
    choose(&mut s, "diagram", "render");
    assert!(has(&s, "camera") && has(&s, "simulated/render_hint"));
    choose(&mut s, "camera", "top");
    s.dispatch(UiEvent::press("trace"));
    let (run, c_step, g_step) = match s.take_effects().as_slice() {
        [Effect::Intent { name, arg }] => {
            assert_eq!(name, intent::GPU_TRACE);
            assert_eq!(arg["photons"], 10_000);
            assert!(arg["cover"].is_null());
            assert_eq!(arg["camera"]["eye"][1].as_f64().unwrap() as f32, 1.45);
            (
                arg["run"].as_u64().unwrap() as u32,
                arg["c_step"].as_f64().unwrap(),
                arg["g_step"].as_f64().unwrap(),
            )
        }
        other => panic!("{other:?}"),
    };
    assert_eq!(run, s.model().run());
    assert!(s.model().running && s.model().traced().is_none());
    // what a tracer of the shell's finds: the detector's bins on the grid
    // that was asked for
    let source = s.model().source().unwrap();
    let bins = {
        let sim = Simulation::new(&source);
        let config = sim.config(10_000, 7);
        assert_eq!(
            (config.detector_c_resolution, config.detector_g_resolution),
            (c_step, g_step)
        );
        eulumdat_goniosim::Tracer::trace(&sim.scene(), &config)
            .detector
            .bins()
            .clone()
    };
    // the answer of an older run is not taken
    s.update(|m, _| m.gpu_done(run + 1, 10_000, &bins, None));
    assert!(s.model().traced().is_none());
    // the answer: every photon in a bin, and a picture
    let picture = vec![200u8; 4 * 3 * 4];
    s.update(|m, _| m.gpu_done(run, 10_000, &bins, Some((4, 3, picture.clone()))));
    let t = s.model().traced().unwrap().clone();
    assert_eq!(t.photons, 10_000);
    assert!((t.transmitted - 1.0).abs() < 1e-9);
    assert!(t.ldt.luminaire_name.ends_with("(GPU sim)"));
    assert!((flux(&t.ldt) / flux(&source) - 1.0).abs() < 0.05);
    assert!(!s.model().running && has(&s, "simulated/render"));
    match s.resource("simulated/room") {
        Some(Resource::Bytes { mime, bytes }) => {
            assert_eq!(mime, "image/png");
            assert_eq!(&bytes[1..4], b"PNG");
        }
        _ => panic!("the picture"),
    }
    // another camera: the picture is the next trace's
    choose(&mut s, "camera", "floor");
    assert!(has(&s, "simulated/render_hint"));
    // a cover goes with the request
    choose(&mut s, "cover/material", "opal-pmma");
    s.dispatch(UiEvent::press("trace"));
    let run = match s.take_effects().as_slice() {
        [Effect::Intent { arg, .. }] => {
            assert_eq!(arg["cover"]["transmittance_pct"], 50.0);
            assert_eq!(arg["cover"]["distance_mm"], 40.0);
            arg["run"].as_u64().unwrap() as u32
        }
        other => panic!("{other:?}"),
    };
    // the GPU gives up: the CPU traces, and the screen says so
    s.update(|m, _| m.gpu_failed(run));
    finish(&mut s);
    assert!(s.take_effects().is_empty());
    let m = s.model();
    assert!(!m.gpu && m.gpu_failed && has(&s, "gpu_failed"));
    assert_eq!(m.done(), 10_000);
    assert!(m.traced().unwrap().transmitted < 0.9);
    // a spectral trace is the CPU's, whatever the engine chosen
    let app = app_with("demo-led-3000k");
    let env = Env::new("en").in_app(&app).with_caps(&[CAP_GPU_TRACER]);
    let mut s: Session<Goniometer> = Session::open(env, &Vec::new());
    choose(&mut s, "photons", "10000");
    choose(&mut s, "engine", "gpu");
    assert!(has(&s, "cpu_note"));
    s.dispatch(UiEvent::press("trace"));
    assert!(s.take_effects().is_empty());
    finish(&mut s);
    assert!(s.model().traced().unwrap().spectral.is_some());
}

#[test]
fn samples_the_link_and_every_language() {
    // a page without the rest of the app offers samples
    let app = AppCtx::new();
    let mut s: Session<Goniometer> = Session::open(Env::new("en").in_app(&app), &Vec::new());
    assert!(has(&s, "source/sample") && has(&s, "source/none"));
    assert!(has(&s, "original/none"));
    // (nothing to trace yet)
    s.dispatch(UiEvent::press("trace"));
    assert!(!s.model().running);
    choose(&mut s, "source/sample", "projector");
    assert_eq!(app.luminaire().unwrap().name, "projector.ldt");
    assert_eq!(text_of(&s, "source/name"), "projector.ldt");
    // (with a luminaire the samples are a host's choice)
    assert!(!has(&s, "source/sample"));
    s.update(|m, _| m.samples = true);
    assert_eq!(options(&s, "source/sample").0, "projector");

    // the link
    let link = [
        ("cover", "satin-glass"),
        ("photons", "5000000"),
        ("gdiagram", "heatmap"),
    ];
    let s = open_in(&app, &link);
    let m = s.model();
    assert_eq!(
        (m.cover, m.target, m.diagram),
        (CoverPreset::SatinGlass, 5_000_000, DiagramKind::Heatmap)
    );
    assert_eq!(
        s.link(),
        link.map(|(k, v)| (k.to_string(), v.to_string())).to_vec()
    );
    // (a picture of a room needs a shell that makes one: the usual view)
    let s = open_in(&app, &[("gdiagram", "render"), ("photons", "7")]);
    assert_eq!(s.model().target, 1_000_000);
    assert_eq!(options(&s, "diagram").0, "polar");

    // a page of a host: no title of its own
    let env = Env::new("de").in_app(&app);
    let page: Session<Goniometer> =
        Session::with_model(env.clone(), Goniometer::page(&env, &Vec::new()));
    assert_eq!(title(&page), "");
    for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let env = Env::new(lang).in_app(&app).with_caps(&[CAP_GPU_TRACER]);
        let s: Session<Goniometer> = Session::open(
            env,
            &[("cover".to_string(), "opal-pmma".to_string())].to_vec(),
        );
        assert_eq!(s.table().problems(), Vec::<String>::new(), "{lang}");
        assert!(!title(&s).is_empty(), "{lang}");
        assert!(has(&s, "cover/filter") && has(&s, "engine"), "{lang}");
    }
}
