//! What the tools of a running app share: the luminaire being worked on,
//! the sensors at hand, the units. One [`AppCtx`] per app; every screen's
//! environment carries it ([`crate::ui::Env::app`]).
//!
//! A screen reads it when it opens and whenever it is refreshed
//! (`derive`): when one tool changes the shared state, every open screen is
//! refreshed and shows the same luminaire. A screen changes it from a
//! handler (`cx.env.app.edit_ldt(…)`, `open_file`).
//!
//! On the web the older views keep their own state for now; a bridge keeps
//! the two in step until the last of them has moved.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock, Weak};

use eulumdat::atla::LuminaireOpticalData;
use eulumdat::{Eulumdat, UnitSystem};

use crate::sensors::SensorEntry;

/// The luminaire the app works on.
#[derive(Clone)]
pub struct Luminaire {
    /// What it is called for the user: a file's name, a template's.
    pub name: String,
    /// The document: photometry, spectrum, header (what is saved).
    pub doc: Arc<LuminaireOpticalData>,
    /// The same as an LDT, for the tools that read one (kept in step).
    pub ldt: Arc<Eulumdat>,
    /// The lamp set the tools look at.
    pub lamp_set: usize,
    /// Its 3D body as an L3D file (a GLDF variant's model), when it has
    /// one: the Light scene draws it.
    pub body: Option<Arc<Vec<u8>>>,
}

impl Luminaire {
    pub fn from_doc(name: impl Into<String>, doc: LuminaireOpticalData) -> Self {
        let ldt = doc.to_eulumdat();
        Self {
            name: name.into(),
            doc: Arc::new(doc),
            ldt: Arc::new(ldt),
            lamp_set: 0,
            body: None,
        }
    }

    /// The same luminaire with its 3D body (an L3D file's bytes).
    pub fn with_body(mut self, l3d: Vec<u8>) -> Self {
        self.body = Some(Arc::new(l3d));
        self
    }

    pub fn from_ldt(name: impl Into<String>, ldt: Eulumdat) -> Self {
        // the document keeps the LDT it was made from, so the way back is exact
        Self::from_doc(name, LuminaireOpticalData::from_eulumdat(&ldt))
    }

    /// A luminaire file's content by its name's ending: EULUMDAT (`.ldt`),
    /// IES LM-63 (`.ies`), a TM-33 / ATLA document (`.xml`, `.json`). The
    /// error says why it could not be read.
    pub fn from_file(name: &str, bytes: &[u8]) -> Result<Self, String> {
        let text = text_of(bytes);
        let ending = name
            .rsplit_once('.')
            .map_or(String::new(), |(_, e)| e.to_lowercase());
        match ending.as_str() {
            "ldt" => {
                let ldt = Eulumdat::parse(&text).map_err(|e| e.to_string())?;
                Ok(Self::from_ldt(name, ldt))
            }
            "ies" => {
                let ldt = eulumdat::IesParser::parse(&text).map_err(|e| e.to_string())?;
                Ok(Self::from_ldt(name, ldt))
            }
            "xml" | "json" => {
                let doc = eulumdat::atla::parse(&text).map_err(|e| e.to_string())?;
                Ok(Self::from_doc(name, doc))
            }
            _ => Err(format!("{name}: not a kind of file the app opens")),
        }
    }
}

/// The state all screens of an app share.
#[derive(Clone, Default)]
pub struct AppState {
    /// The luminaire in work (`None` until one is opened).
    pub luminaire: Option<Luminaire>,
    /// Counts the luminaire's changes (another file, an edit).
    pub luminaire_rev: u64,
    /// The luminaire the one in work is compared with (the Compare tool's
    /// second file: chosen there, or handed over by another tool).
    pub other: Option<Luminaire>,
    /// The sensors at hand (opened files, a GLDF's, the demo ones).
    pub sensors: Vec<SensorEntry>,
    pub units: UnitSystem,
    /// The photometric observer per-lux values are given for (the 2°
    /// observer V(λ) is the norm; the 10° one is for comparison).
    pub observer: eulumdat_spectrum::observer::Observer,
    /// The user's projects and the one in use (kept by shells that keep
    /// projects: [`AppCtx::set_projects`]).
    pub projects: crate::projects::Projects,
    /// The shell keeps projects: opened files join the one in use.
    pub keeps_projects: bool,
}

type Watcher = Arc<dyn Fn() + Send + Sync>;

/// What a part of the app keeps while the app runs ([`AppCtx::kept`]).
type Kept = Arc<dyn std::any::Any + Send + Sync>;

#[derive(Default)]
struct Shared {
    state: RwLock<AppState>,
    version: AtomicU64,
    watchers: Mutex<Vec<(u64, Watcher)>>,
    next: AtomicU64,
    kept: Mutex<Vec<(&'static str, Kept)>>,
}

/// The app's shared state, as every screen holds it. Cloning it gives the
/// same state.
#[derive(Clone, Default)]
pub struct AppCtx {
    shared: Arc<Shared>,
}

/// Keeps a watcher of an [`AppCtx`] told; dropping it ends that.
pub struct Watch {
    shared: Weak<Shared>,
    id: u64,
}

impl Drop for Watch {
    fn drop(&mut self) {
        if let Some(shared) = self.shared.upgrade() {
            if let Ok(mut watchers) = shared.watchers.lock() {
                watchers.retain(|(id, _)| *id != self.id);
            }
        }
    }
}

/// What a file turned out to be when the app opened it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opened {
    /// A luminaire: it is the one in work now.
    Luminaire,
    /// A sensor: it joined the sensors at hand.
    Sensor,
    /// A spectrum: attached to the luminaire in work.
    Spectrum,
    /// A project file: a project of the user's now, the one in use.
    Project,
}

impl AppCtx {
    pub fn new() -> Self {
        Self::default()
    }

    /// True when both are the same app's state.
    pub fn same(&self, other: &AppCtx) -> bool {
        Arc::ptr_eq(&self.shared, &other.shared)
    }

    /// Counts every change of the shared state.
    pub fn version(&self) -> u64 {
        self.shared.version.load(Ordering::Acquire)
    }

    pub fn read<R>(&self, read: impl FnOnce(&AppState) -> R) -> R {
        let state = self.shared.state.read().unwrap_or_else(|e| e.into_inner());
        read(&state)
    }

    /// Change the shared state; whoever watches is told afterwards.
    pub fn update<R>(&self, change: impl FnOnce(&mut AppState) -> R) -> R {
        let result = {
            let mut state = self.shared.state.write().unwrap_or_else(|e| e.into_inner());
            change(&mut state)
        };
        self.shared.version.fetch_add(1, Ordering::AcqRel);
        // (outside the lock: a watcher may read)
        let watchers: Vec<Watcher> = self
            .shared
            .watchers
            .lock()
            .map(|w| w.iter().map(|(_, f)| f.clone()).collect())
            .unwrap_or_default();
        for told in watchers {
            told();
        }
        result
    }

    /// Be told of every change (from the thread that made it) for as long
    /// as the returned [`Watch`] lives.
    pub fn watch(&self, told: impl Fn() + Send + Sync + 'static) -> Watch {
        let id = self.shared.next.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut watchers) = self.shared.watchers.lock() {
            watchers.push((id, Arc::new(told)));
        }
        Watch {
            shared: Arc::downgrade(&self.shared),
            id,
        }
    }

    /// What a part of the app keeps for as long as the app runs, made on
    /// first use: every screen that asks for `key` gets the same one (the
    /// Lisp console's interpreter and history: a script that shows another
    /// tool finds its console as it left it). Not part of the state: no one
    /// is told of its changes.
    pub fn kept<T: Default + Send + Sync + 'static>(&self, key: &'static str) -> Arc<T> {
        let mut kept = self.shared.kept.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, any)) = kept.iter().find(|(k, _)| *k == key) {
            if let Ok(found) = any.clone().downcast::<T>() {
                return found;
            }
        }
        let made = Arc::new(T::default());
        kept.retain(|(k, _)| *k != key);
        kept.push((key, made.clone()));
        made
    }

    // ------------------------------------------------------- the luminaire

    pub fn luminaire(&self) -> Option<Luminaire> {
        self.read(|s| s.luminaire.clone())
    }

    /// The luminaire's LDT and how often the luminaire has changed.
    pub fn ldt(&self) -> (Option<Arc<Eulumdat>>, u64) {
        self.read(|s| (s.luminaire.as_ref().map(|l| l.ldt.clone()), s.luminaire_rev))
    }

    /// Another luminaire is the one in work.
    pub fn set_luminaire(&self, luminaire: Luminaire) {
        self.update(|s| {
            s.luminaire = Some(luminaire);
            s.luminaire_rev += 1;
        });
    }

    /// The luminaire the one in work is compared with.
    pub fn other(&self) -> Option<Luminaire> {
        self.read(|s| s.other.clone())
    }

    /// Compare the luminaire in work with this one (`None`: with none).
    pub fn set_other(&self, other: Option<Luminaire>) {
        self.update(|s| s.other = other);
    }

    /// Change the luminaire through its LDT (a value of its table, a header
    /// field). Nothing happens without a luminaire or when `change` leaves
    /// it as it was.
    pub fn edit_ldt(&self, change: impl FnOnce(&mut Eulumdat)) {
        let Some(mut luminaire) = self.luminaire() else {
            return;
        };
        let mut ldt = (*luminaire.ldt).clone();
        change(&mut ldt);
        if ldt == *luminaire.ldt {
            return;
        }
        // the document follows, keeping what an LDT cannot hold (a
        // spectrum, BIM data, the header's further fields)
        luminaire.doc = Arc::new(luminaire.doc.with_eulumdat(&ldt));
        luminaire.ldt = Arc::new(ldt);
        self.set_luminaire(luminaire);
    }

    /// Attach a spectrum file (`.spd`, `.csv`, `.spdx`) to the luminaire in
    /// work: the emitter of the lamp set looked at gets it, the photometry
    /// stays as it is. The error says why not (no luminaire, no spectrum in
    /// the file).
    pub fn attach_spectrum(&self, name: &str, text: &str) -> Result<(), String> {
        let spectrum = crate::spectral::spectrum_from_file(name, text)?;
        let Some(mut luminaire) = self.luminaire() else {
            return Err("no luminaire to attach it to".to_string());
        };
        let mut doc = (*luminaire.doc).clone();
        eulumdat::atla::spd_loader::attach_spd(&mut doc, &spectrum, Some(luminaire.lamp_set));
        luminaire.doc = Arc::new(doc);
        self.set_luminaire(luminaire);
        // the project's luminaire keeps it (every time it is opened)
        self.update(|s| {
            let project = s.projects.current_id().to_string();
            let active = s.projects.current().and_then(|p| p.active.clone());
            if let Some(item) = active {
                s.projects.attach_spectrum(&project, &item, name, text);
            }
        });
        Ok(())
    }

    // --------------------------------------------------------------- files

    /// Open a file by what it is: a luminaire (EULUMDAT, IES LM-63, ATLA /
    /// TM-33 XML or JSON) becomes the one in work, a sensor (a sensor LDT,
    /// SensXML) joins the sensors at hand, a spectrum (SPD, SPDX, CSV) is
    /// attached to the luminaire in work, a project file becomes a project.
    /// Where the shell keeps projects, luminaires, sensors and attached
    /// spectra join the project in use (in the Demo a new one starts).
    pub fn open_file(&self, name: &str, bytes: &[u8]) -> Result<Opened, String> {
        let text = text_of(bytes);
        if crate::projects::is_project_file(name, &text) {
            let id = self.update(|s| s.projects.import(&text))?;
            self.choose_project(&id);
            return Ok(Opened::Project);
        }
        if crate::projects::is_spectrum(name) {
            self.attach_spectrum(name, &text)?;
            return Ok(Opened::Spectrum);
        }
        let ending = name
            .rsplit_once('.')
            .map_or(String::new(), |(_, e)| e.to_lowercase());
        #[cfg(feature = "gldf")]
        if ending == "gldf" {
            let opened = crate::screens::gldf::open_in_app(self, name, bytes)?;
            self.keep_item(name, bytes, crate::project::ItemKind::Luminaire);
            return Ok(opened);
        }
        let sens_xml = bytes.windows(8).take(800).any(|w| w == b"<SensXML");
        let sensor_ldt = ending == "ldt"
            && Eulumdat::parse(&text).is_ok_and(|ldt| eulumdat::sensor::is_sensor_ldt(&ldt));
        if sens_xml || sensor_ldt {
            let kind = if sens_xml {
                "sensor/sensxml"
            } else {
                "sensor/sensldt"
            };
            let opened = self.add_sensor(name, kind, bytes)?;
            self.keep_item(name, bytes, crate::project::ItemKind::Sensor);
            return Ok(opened);
        }
        self.set_luminaire(Luminaire::from_file(name, bytes)?);
        self.keep_item(name, bytes, crate::project::ItemKind::Luminaire);
        Ok(Opened::Luminaire)
    }

    /// A file the user opened joins the project in use (where the shell
    /// keeps projects).
    fn keep_item(&self, name: &str, bytes: &[u8], kind: crate::project::ItemKind) {
        if !self.read(|s| s.keeps_projects) {
            return;
        }
        let item = crate::projects::item_of(name, bytes, kind);
        self.update(|s| {
            s.projects.add(item);
        });
    }

    fn add_sensor(&self, name: &str, content_type: &str, bytes: &[u8]) -> Result<Opened, String> {
        let entry = SensorEntry::from_bytes(name, content_type, bytes)
            .ok_or_else(|| format!("{name}: the sensor file could not be read"))?;
        self.update(|s| {
            // the same file again takes the place of its older copy, on top
            s.sensors.retain(|e| e.name != entry.name);
            s.sensors.insert(0, entry);
        });
        Ok(Opened::Sensor)
    }

    // ------------------------------------------------------------ projects

    /// Keep projects in `projects` from now on (a shell's start); the one in
    /// use comes back with its luminaire and sensors.
    pub fn set_projects(&self, projects: crate::projects::Projects) {
        let current = projects.current_id().to_string();
        self.update(|s| {
            s.projects = projects;
            s.keeps_projects = true;
        });
        if current != crate::project::DEMO_ID {
            self.choose_project(&current);
        }
    }

    /// Use another project: its luminaire (the one open last) is the one in
    /// work and its sensors are the sensors at hand (the Demo: the samples,
    /// none of the user's sensors).
    pub fn choose_project(&self, id: &str) {
        let (luminaire, sensors) = self.update(|s| {
            s.projects.choose(id);
            let Some(p) = s.projects.current() else {
                return (None, Vec::new());
            };
            let luminaire = p
                .active_luminaire()
                .and_then(|item| crate::projects::luminaire_of(item).ok());
            let sensors: Vec<SensorEntry> = p
                .sensors()
                .filter_map(|item| {
                    SensorEntry::from_bytes(
                        &item.name,
                        item.sensor_content_type(),
                        item.content.as_bytes(),
                    )
                })
                .collect();
            (luminaire, sensors)
        });
        let is_demo = self.read(|s| s.projects.is_demo());
        self.update(|s| {
            if !is_demo || !s.sensors.iter().all(SensorEntry::is_demo) {
                s.sensors = sensors;
            }
        });
        if let Some(l) = luminaire {
            self.set_luminaire(l);
        }
    }

    /// Open an item of the project in use: a luminaire is the one in work
    /// (and kept as the project's open one), a sensor joins the sensors.
    pub fn open_item(&self, item: &str) -> Result<Opened, String> {
        let found = self.read(|s| {
            s.projects
                .current()
                .and_then(|p| p.items.iter().find(|i| i.id == item).cloned())
        });
        let Some(found) = found else {
            return Err(format!("{item}: not in the project"));
        };
        match found.kind {
            crate::project::ItemKind::Luminaire => {
                let l = crate::projects::luminaire_of(&found)?;
                self.set_luminaire(l);
                self.update(|s| {
                    let project = s.projects.current_id().to_string();
                    s.projects.set_active(&project, item);
                });
                Ok(Opened::Luminaire)
            }
            crate::project::ItemKind::Sensor => self.add_sensor(
                &found.name,
                found.sensor_content_type(),
                found.content.as_bytes(),
            ),
            _ => Err(format!("{}: opened elsewhere", found.name)),
        }
    }
}

/// A luminaire to start from ("New" in the File menu): one LED lamp,
/// 1000 lm, 10 W, 3000 K, Ra 80, a rotationally symmetric downlight.
pub fn new_document() -> LuminaireOpticalData {
    use eulumdat::atla::{ColorRendering, Emitter, IntensityDistribution};
    let mut doc = LuminaireOpticalData::new();
    doc.header.manufacturer = Some("New Luminaire".to_string());
    doc.header.description = Some("Default luminaire".to_string());
    let g_angles: Vec<f64> = (0..19).map(|i| i as f64 * 5.0).collect();
    let intensities = vec![vec![
        100.0, 99.0, 96.0, 91.0, 84.0, 75.0, 64.0, 51.0, 36.0, 25.0, 16.0, 9.0, 4.0, 2.0, 1.0, 0.5,
        0.2, 0.1, 0.0,
    ]];
    doc.emitters.push(Emitter {
        quantity: 1,
        description: Some("LED".to_string()),
        rated_lumens: Some(1000.0),
        input_watts: Some(10.0),
        cct: Some(3000.0),
        color_rendering: Some(ColorRendering {
            ra: Some(80.0),
            ..Default::default()
        }),
        intensity_distribution: Some(IntensityDistribution {
            horizontal_angles: vec![0.0],
            vertical_angles: g_angles,
            intensities,
            ..Default::default()
        }),
        ..Default::default()
    });
    doc
}

/// A file's text: UTF-8, or Latin-1 as older photometry files are written.
pub fn text_of(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => text.trim_start_matches('\u{feff}').to_string(),
        Err(_) => bytes.iter().map(|b| *b as char).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROAD: &str = include_str!("../../eulumdat-scene/samples/road_luminaire.ldt");

    #[test]
    fn a_change_is_seen_by_everyone_who_watches() {
        let app = AppCtx::new();
        let seen = Arc::new(AtomicU64::new(0));
        let watch = app.watch({
            let (seen, app) = (seen.clone(), app.clone());
            // (a watcher may read the state it is told of)
            move || seen.store(app.version(), Ordering::Relaxed)
        });
        assert!(app.luminaire().is_none());
        assert_eq!(
            app.open_file("road.ldt", ROAD.as_bytes()),
            Ok(Opened::Luminaire)
        );
        assert_eq!(seen.load(Ordering::Relaxed), 1);
        let (ldt, rev) = app.ldt();
        assert_eq!(rev, 1);
        assert!(ldt.unwrap().luminous_flux() > 1000.0);
        // a clone is the same state
        let other = app.clone();
        assert!(other.same(&app) && !AppCtx::new().same(&app));
        other.update(|s| s.units = UnitSystem::Imperial);
        assert_eq!(seen.load(Ordering::Relaxed), 2);
        // not told any more
        drop(watch);
        app.update(|_| {});
        assert_eq!((seen.load(Ordering::Relaxed), app.version()), (2, 3));
    }

    #[test]
    fn an_edit_through_the_ldt_keeps_document_and_ldt_in_step() {
        let app = AppCtx::new();
        app.edit_ldt(|ldt| ldt.luminaire_name = "nothing to edit".into());
        assert_eq!(app.version(), 0);
        app.open_file("road.ldt", ROAD.as_bytes()).unwrap();
        let before = app.luminaire().unwrap();
        // the way back from the document is the file that was opened
        assert_eq!(before.doc.to_eulumdat().to_ldt(), before.ldt.to_ldt());
        // an edit that changes nothing is none
        app.edit_ldt(|_| {});
        assert_eq!(app.ldt().1, 1);
        app.edit_ldt(|ldt| ldt.intensities[0][0] += 10.0);
        let after = app.luminaire().unwrap();
        assert_eq!(app.ldt().1, 2);
        assert_eq!(
            after.ldt.intensities[0][0],
            before.ldt.intensities[0][0] + 10.0
        );
        assert_eq!(
            after.doc.to_eulumdat().intensities[0][0],
            after.ldt.intensities[0][0]
        );
        assert_eq!(after.name, "road.ldt");
    }

    #[test]
    fn files_are_opened_by_what_they_are() {
        let app = AppCtx::new();
        // a sensor LDT and a SensXML join the sensors
        let sensor = include_bytes!("../demo/demo_ceiling_360.ldt");
        assert_eq!(app.open_file("ceiling.ldt", sensor), Ok(Opened::Sensor));
        let xml = include_bytes!("../demo/demo_ceiling_sensxml.xml");
        assert_eq!(app.open_file("ceiling.xml", xml), Ok(Opened::Sensor));
        assert_eq!(app.open_file("ceiling.ldt", sensor), Ok(Opened::Sensor));
        assert!(app.luminaire().is_none());
        assert_eq!(
            app.read(|s| s.sensors.iter().map(|e| e.name.clone()).collect::<Vec<_>>()),
            ["ceiling.ldt", "ceiling.xml"]
        );
        // what is no file of ours says so and changes nothing
        let version = app.version();
        assert!(app.open_file("notes.txt", b"hello").is_err());
        assert!(app.open_file("broken.ldt", b"not an ldt").is_err());
        assert_eq!(app.version(), version);
        // Latin-1 as old LDT files are written
        assert_eq!(text_of(&[b'L', 0xfc, b'x']), "L\u{fc}x");
        assert_eq!(text_of("\u{feff}Lüx".as_bytes()), "Lüx");
    }
}
