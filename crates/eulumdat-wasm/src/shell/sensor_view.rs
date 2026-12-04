//! Sensors tab: presence / motion detectors.
//!
//! The screen itself is shared Rust (`eulumdat_app::screens::sensors`),
//! drawn by the screen renderer. This module keeps what the rest of the web
//! app shares with it: the app's sensor list, the tab's choices as signals
//! (the dashboard's and the File menu's report and the Interior designer
//! read them), and the component that hosts the screen.

use crate::i18n::use_locale;
use crate::screen::{web_env, ScreenHandle};
use eulumdat::sensor::{Motion, SensorDiagram};
use eulumdat::Eulumdat;
use eulumdat_app::screens::sensors::{intent, SensorScreen, CAP_CSS_VARIABLES};
pub use eulumdat_app::sensors::{demo_sensor_sources, demo_sensors, SensorEntry as SensorFile};
use eulumdat_app::ui::Effect as ShellEffect;
use leptos::prelude::*;
use std::sync::Arc;

/// Add the demo sensors to `files` unless they are already there.
pub fn add_demo(files: RwSignal<Vec<SensorFile>>) {
    // With projects: the Demo project has them, a user project gets them
    // as items (the sensor list follows the project).
    if let Some(ctx) = super::projects_ui::ctx() {
        ctx.add_demo_sensors();
        return;
    }
    files.update(|v| {
        for d in demo_sensors() {
            if !v.iter().any(|e| e.name == d.name) {
                v.push(d);
            }
        }
    });
}

/// An opened `.ldt` that was recognised as a sensor LDT (`is_sensor_ldt`)
/// and went to the Sensors tab (context): the tab shows a note with "open
/// as luminaire instead", which hands the file back to the app through
/// `open_as_luminaire`.
#[derive(Clone, Copy)]
pub struct RecognisedSensorLdt {
    /// (file name, content) of the last recognised file.
    pub notice: RwSignal<Option<(String, String)>>,
    /// Set by the tab's button; the app loads it as a luminaire.
    pub open_as_luminaire: RwSignal<Option<(String, String)>>,
}

/// Sensors known to the app (context), filled by the GLDF / SensXML loaders.
#[derive(Clone, Copy)]
pub struct SensorFiles(pub RwSignal<Vec<SensorFile>>);

/// State of the Sensors tab, app-wide: the tab keeps it across tab
/// switches, and the PDF report (dashboard, File menu) uses the sensor the
/// user picked.
#[derive(Clone, Copy)]
pub struct SensorUi {
    pub files: RwSignal<Vec<SensorFile>>,
    pub selected: RwSignal<usize>,
    pub use_loaded: RwSignal<bool>,
    pub kind: RwSignal<SensorDiagram>,
    pub height: RwSignal<f64>,
    pub planning: RwSignal<bool>,
    pub motion: RwSignal<Motion>,
    /// C-plane of the polar / cartesian views and the cut on the plan
    /// (`None` = the default C0–C180 / C90–C270 overview).
    pub c_plane: RwSignal<Option<f64>>,
    /// A real luminaire is loaded (not the default "New Luminaire").
    pub luminaire_loaded: RwSignal<bool>,
}

impl SensorUi {
    pub fn new(files: RwSignal<Vec<SensorFile>>) -> Self {
        Self {
            files,
            selected: RwSignal::new(0),
            use_loaded: RwSignal::new(false),
            kind: RwSignal::new(SensorDiagram::Plan),
            height: RwSignal::new(eulumdat::sensor::REFERENCE_DEPTH),
            planning: RwSignal::new(false),
            motion: RwSignal::new(Motion::Tangential),
            c_plane: RwSignal::new(None),
            luminaire_loaded: RwSignal::new(false),
        }
    }

    /// Deep link, applied once at startup: `sensor=ldt` views the loaded
    /// LDT as a sensor, `sensor=demo` adds the demo sensors,
    /// `sensorview=plan|polar|cartesian|heatmap|3d`, `height=2.5`.
    pub fn apply_link(&self, params: &[(String, String)]) {
        for (k, v) in params {
            match (k.as_str(), v.as_str()) {
                ("sensor", "ldt" | "loaded") => self.use_loaded.set(true),
                ("sensor", "demo") => add_demo(self.files),
                ("sensorview", view) => {
                    let kind = match view {
                        "polar" => Some(SensorDiagram::Polar),
                        "cartesian" => Some(SensorDiagram::Cartesian),
                        "heatmap" => Some(SensorDiagram::Heatmap),
                        "3d" | "volume" => Some(SensorDiagram::Volume3d),
                        "plan" => Some(SensorDiagram::Plan),
                        _ => None,
                    };
                    if let Some(kind) = kind {
                        self.kind.set(kind);
                    }
                }
                ("height", h) => {
                    if let Ok(h) = h.parse::<f64>() {
                        self.height.set(h.clamp(1.0, 20.0));
                    }
                }
                ("cplane", c) => {
                    if let Ok(c) = c.parse::<f64>() {
                        self.c_plane.set(Some(c.rem_euclid(360.0)));
                    }
                }
                _ => {}
            }
        }
    }

    /// The name of the sensor at `index` of the tab's list (the app's
    /// sensors, then the loaded file when it is viewed as one).
    fn name_at(
        files: &[SensorFile],
        use_loaded: bool,
        loaded_label: &str,
        index: usize,
    ) -> Option<String> {
        let n = files.len() + usize::from(use_loaded);
        let i = index.min(n.checked_sub(1)?);
        Some(match files.get(i) {
            Some(f) => f.name.clone(),
            None => loaded_label.to_string(),
        })
    }

    /// The tab's state as the shared screen's model (untracked).
    fn screen(&self, ldc: &Eulumdat, loaded_label: &str) -> SensorScreen {
        let files = self.files.get_untracked();
        let use_loaded = self.use_loaded.get_untracked();
        // the as-loaded file, not the ATLA round trip (that recomputes the
        // direct ratios = the sensor parameters)
        let lossless = super::page::lossless_ldc(ldc).unwrap_or_else(|| ldc.clone());
        let mut m = SensorScreen::hosted();
        m.selected = Self::name_at(
            &files,
            use_loaded,
            loaded_label,
            self.selected.get_untracked(),
        );
        m.sensors = files;
        m.loaded_file = Some((loaded_label.to_string(), Arc::new(lossless)));
        m.use_loaded = use_loaded;
        m.kind = self.kind.get_untracked();
        m.height = self.height.get_untracked();
        m.planning = self.planning.get_untracked();
        m.motion = self.motion.get_untracked();
        m.c_plane = self.c_plane.get_untracked();
        m
    }
}

/// The Sensors tab: the shared screen, fed from the app's state.
#[component]
pub fn SensorView(ldc: ReadSignal<Eulumdat>) -> impl IntoView {
    let locale = use_locale();
    let (language, _) = crate::i18n::use_language();
    let ui = use_context::<SensorUi>().unwrap_or_else(|| {
        SensorUi::new(
            use_context::<SensorFiles>()
                .map(|f| f.0)
                .unwrap_or_else(|| RwSignal::new(Vec::new())),
        )
    });
    // contexts are taken now: a handler cannot look them up
    let recognised = use_context::<RecognisedSensorLdt>();
    let report_spectrum = use_context::<super::page::ReportSpectrum>();
    let dark = super::theme::use_theme() == super::theme::ThemeMode::Dark;
    let env = move || {
        web_env(language.get().code(), Arc::new(locale.get()), dark).with_caps(&[CAP_CSS_VARIABLES])
    };
    let loaded_label = move || locale.get().ui.sensor.loaded_ldt.clone();
    let screen = ScreenHandle::new(
        untrack(env),
        ui.screen(&ldc.get_untracked(), &untrack(loaded_label)),
    );

    // ---- the app's state → the screen
    Effect::new({
        let screen = screen.clone();
        move |first: Option<()>| {
            let env = env();
            if first.is_some() {
                screen.set_env(env);
            }
        }
    });
    Effect::new({
        let screen = screen.clone();
        move |_| {
            let files = ui.files.get();
            let use_loaded = ui.use_loaded.get();
            let selected =
                SensorUi::name_at(&files, use_loaded, &loaded_label(), ui.selected.get());
            let (kind, height, planning, motion, c_plane) = (
                ui.kind.get(),
                ui.height.get(),
                ui.planning.get(),
                ui.motion.get(),
                ui.c_plane.get(),
            );
            screen.update(move |m| {
                if m.sensors != files {
                    m.sensors = files;
                }
                m.use_loaded = use_loaded;
                m.selected = selected;
                m.kind = kind;
                m.height = height;
                m.planning = planning;
                m.motion = motion;
                m.c_plane = c_plane;
            });
        }
    });
    Effect::new({
        let screen = screen.clone();
        move |_| {
            let ldt = ldc.get();
            let label = loaded_label();
            let lossless = super::page::lossless_ldc(&ldt).unwrap_or_else(|| ldt.clone());
            let luminaire = ui.luminaire_loaded.get().then(|| Arc::new(ldt));
            let spectrum = report_spectrum
                .and_then(|s| s.0.get())
                .map(|(spd, name)| (Arc::new(spd), name));
            screen.update(move |m| {
                m.loaded_file = Some((label, Arc::new(lossless)));
                m.luminaire = luminaire;
                m.spectrum = spectrum;
            });
        }
    });
    Effect::new({
        let screen = screen.clone();
        move |_| {
            let name = recognised.and_then(|r| r.notice.get().map(|(name, _)| name));
            screen.update(move |m| m.recognised = name);
        }
    });

    // ---- what the user set → the app's state
    screen.on_change(move |m: &SensorScreen| {
        fn set<T: PartialEq + Clone + Send + Sync + 'static>(signal: RwSignal<T>, value: &T) {
            if signal.with_untracked(|now| now != value) {
                signal.set(value.clone());
            }
        }
        set(ui.use_loaded, &m.use_loaded);
        set(ui.kind, &m.kind);
        set(ui.height, &m.height);
        set(ui.planning, &m.planning);
        set(ui.motion, &m.motion);
        set(ui.c_plane, &m.c_plane);
        // the chosen sensor, as its place in the tab's list
        if let Some(name) = m.current().map(|e| e.name.as_str()) {
            let files = ui.files.get_untracked();
            let index = files
                .iter()
                .position(|f| f.name == name)
                .unwrap_or(files.len());
            set(ui.selected, &index);
        }
        // the note about a file taken for a sensor was closed
        if let Some(r) = recognised {
            if m.recognised.is_none() && r.notice.with_untracked(Option::is_some) {
                r.notice.set(None);
            }
        }
    });
    screen.on_effect({
        let screen = screen.clone();
        move |effect| match effect {
            ShellEffect::Intent { name, .. } if name == intent::LOAD_DEMO_SENSORS => {
                add_demo(ui.files)
            }
            ShellEffect::Intent { name, .. } if name == intent::OPEN_AS_LUMINAIRE => {
                if let Some(r) = recognised {
                    if let Some(file) = r.notice.get_untracked() {
                        r.notice.set(None);
                        r.open_as_luminaire.set(Some(file));
                    }
                }
            }
            other => {
                crate::shell::run_effect(&screen, other);
            }
        }
    });

    view! { <div class="sensor-view">{screen.view()}</div> }
}
