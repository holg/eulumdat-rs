//! Projects in the app: the current project (what the dashboard shows),
//! the stored projects, and the dashboard's project bar and sensor rows.
//! The projects are the app's (`eulumdat_app::projects::Projects` in the
//! shared app state, kept in IndexedDB by `crate::projects::WebStorage`):
//! every change goes there, and [`ProjectsCtx`]'s signals mirror them
//! (shared screens change them too: the context follows).
//!
//! Every opened file goes through [`ProjectsCtx::add`]: into the current
//! project, or, while the read-only Demo project is shown, into a new
//! "Untitled project". The app's sensor list (`SensorFiles`) is rebuilt
//! from the current project ([`ProjectsCtx::sensor_files`]).

use std::cell::Cell;

use leptos::prelude::*;

use super::sensor_view::{demo_sensors, SensorFile};
use crate::library::LibrarySource;
use crate::projects::{self, ItemKind, Project, ProjectItem, ProjectMeta, DEMO_ID};

thread_local! {
    static CTX: Cell<Option<ProjectsCtx>> = const { Cell::new(None) };
}

/// The app's projects (set up once in `App`).
pub fn ctx() -> Option<ProjectsCtx> {
    CTX.with(|c| c.get())
}

fn now() -> f64 {
    js_sys::Date::now()
}

/// Projects state (signals, `Copy`).
#[derive(Clone, Copy)]
pub struct ProjectsCtx {
    /// Stored (user) projects, newest change first.
    pub projects: RwSignal<Vec<Project>>,
    /// `DEMO_ID` or the id of a stored project.
    pub current_id: RwSignal<String>,
    /// Localised names for new projects ("Untitled project", "My files",
    /// "copy"), kept current by `App`.
    pub names: RwSignal<(String, String, String)>,
    /// Bumped when the editor should open the current project's luminaire
    /// ([`Self::active_item`]; Demo: the template opened last): after a
    /// reload, when the user picks a project, when a project file is
    /// opened. `App` does the loading.
    pub open_active: RwSignal<u32>,
    /// The "All projects" overview is open.
    pub overview: RwSignal<bool>,
    /// A line for the overview (a project opened from a link, a link
    /// copied, a share that fell back to a download).
    pub notice: RwSignal<Option<String>>,
    /// The project open in the project editor (inside the overview).
    pub editing: RwSignal<Option<String>>,
}

impl ProjectsCtx {
    /// Set up the projects and load the stored ones. `force_demo`: a link
    /// asked for demo content, show the Demo project whatever was current.
    /// `restore`: open the project's luminaire once loaded (not when a link
    /// brings its own luminaire).
    pub fn init(force_demo: bool, restore: bool) -> Self {
        let ctx = Self {
            projects: RwSignal::new(Vec::new()),
            current_id: RwSignal::new(DEMO_ID.to_string()),
            names: RwSignal::new(("Untitled project".into(), "My files".into(), "copy".into())),
            open_active: RwSignal::new(0),
            overview: RwSignal::new(false),
            notice: RwSignal::new(None),
            editing: RwSignal::new(None),
        };
        CTX.with(|c| c.set(Some(ctx)));
        crate::shell::projects::follow(ctx);
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(async move {
            let mut stored = projects::load_all().await;
            let mut start = if force_demo {
                None
            } else {
                projects::load_current_id()
            };
            // The old "recently opened" list becomes a project, once.
            if !projects::library_migrated() {
                let lib = crate::library::load();
                let name = ctx.names.get_untracked().1;
                if let Some(p) = projects::from_library(&lib, &name, now()) {
                    projects::save(&p).await;
                    if start.is_none() && !force_demo {
                        start = Some(p.id.clone());
                    }
                    stored.push(p);
                }
                projects::set_library_migrated();
            }
            let still_demo = crate::shell::projects::install(ctx, stored, start).await;
            if still_demo && restore {
                ctx.request_open();
            }
        });
        #[cfg(not(target_arch = "wasm32"))]
        let _ = (force_demo, restore);
        ctx
    }

    /// The Demo project is shown (tracked).
    pub fn is_demo(&self) -> bool {
        self.current_id.get() == DEMO_ID
    }

    /// Run `f` on the current project (tracked); `None` for the Demo.
    pub fn with_current<R>(&self, f: impl FnOnce(&Project) -> R) -> Option<R> {
        let id = self.current_id.get();
        if id == DEMO_ID {
            return None;
        }
        self.projects.with(|v| v.iter().find(|p| p.id == id).map(f))
    }

    /// Name of the current project (tracked), `None` for the Demo.
    pub fn current_name(&self) -> Option<String> {
        self.with_current(|p| p.name.clone())
    }

    /// Change the current stored project and write it.
    fn mutate(&self, f: impl FnOnce(&mut Project)) {
        self.update_current(true, f);
    }

    /// `touch`: count it as a change (modification time, list order).
    fn update_current(&self, touch: bool, f: impl FnOnce(&mut Project)) {
        let id = self.current_id.get_untracked();
        self.update_project(&id, touch, f);
    }

    /// Change the stored project `id` and write it (the app's projects).
    fn update_project(&self, id: &str, touch: bool, f: impl FnOnce(&mut Project)) {
        crate::shell::projects::edit(*self, id, touch, f);
    }

    /// The signals follow the app's projects (when they changed).
    pub fn refresh(&self) {
        crate::shell::projects::refresh(*self);
    }

    /// Ask the editor to open the current project's luminaire.
    pub fn request_open(&self) {
        self.open_active.update(|n| *n = n.wrapping_add(1));
    }

    /// The luminaire of the current project to show (untracked): the one
    /// open last, else the newest. `None` for the Demo.
    pub fn active_item(&self) -> Option<ProjectItem> {
        self.with_current_untracked(|p| p.active_luminaire().cloned())
            .flatten()
    }

    /// Id of that luminaire (tracked; the dashboard selects its row).
    pub fn active_id(&self) -> Option<String> {
        self.with_current(|p| p.active_luminaire().map(|i| i.id.clone()))
            .flatten()
    }

    /// Attach a spectrum file to the luminaire the editor shows (stored with
    /// it in the project). False in the Demo or without such a luminaire:
    /// the spectrum then only lives in this session.
    pub fn attach_spectrum(&self, name: &str, text: &str) -> bool {
        let Some(id) = self.active_id_untracked() else {
            return false;
        };
        if self.current_id.get_untracked() == DEMO_ID {
            return false;
        }
        let spectrum = crate::projects::AttachedSpectrum {
            name: name.to_string(),
            text: text.to_string(),
        };
        let mut done = false;
        self.mutate(|p| done = p.attach_spectrum(&id, spectrum));
        done
    }

    fn active_id_untracked(&self) -> Option<String> {
        self.with_current_untracked(|p| p.active_luminaire().map(|i| i.id.clone()))
            .flatten()
    }

    /// The editor now shows this item of the current project.
    pub fn set_active(&self, item_id: &str) {
        let known = self
            .with_current_untracked(|p| {
                p.active.as_deref() != Some(item_id)
                    && p.items
                        .iter()
                        .any(|i| i.id == item_id && i.kind == ItemKind::Luminaire)
            })
            .unwrap_or(false);
        if known {
            let id = item_id.to_string();
            self.update_current(false, |p| p.active = Some(id));
        }
    }

    fn taken_names(&self) -> Vec<String> {
        self.projects
            .with_untracked(|v| v.iter().map(|p| p.name.clone()).collect())
    }

    /// Store a new project and make it current.
    fn start(&self, p: Project) {
        crate::shell::projects::start(*self, p);
    }

    /// Add an opened file to the current project; while the Demo is shown
    /// a new "Untitled project" is started with it.
    /// An added luminaire is the one the editor shows.
    pub fn add(&self, name: &str, content: String, kind: ItemKind, source: LibrarySource) {
        let item = ProjectItem::new(name, content, kind, source, now());
        let shown = (kind == ItemKind::Luminaire).then(|| item.id.clone());
        let add = move |p: &mut Project| {
            p.add(item);
            if shown.is_some() {
                p.active = shown;
            }
        };
        if self.current_id.get_untracked() == DEMO_ID {
            let base = self.names.get_untracked().0;
            let mut p = Project::new(&projects::unique_name(&base, &self.taken_names()), now());
            add(&mut p);
            self.start(p);
        } else {
            self.mutate(add);
        }
    }

    /// Keep a file in the current project without opening it in the
    /// editor (a spectrum typed in for a comparison); while the Demo is
    /// shown a new project starts with it. Returns the item id.
    pub fn add_kept(&self, name: &str, content: String, kind: ItemKind) -> String {
        let item = ProjectItem::new(name, content, kind, LibrarySource::LocalFile, now());
        let id = item.id.clone();
        if self.current_id.get_untracked() == DEMO_ID {
            let base = self.names.get_untracked().0;
            let mut p = Project::new(&projects::unique_name(&base, &self.taken_names()), now());
            p.add(item);
            self.start(p);
        } else {
            self.mutate(|p| p.add(item));
        }
        id
    }

    /// Save a Light scene (JSON `SceneDoc`) in the current project; the same
    /// scene again replaces it. While the Demo is shown a new project starts.
    pub fn put_scene(&self, name: &str, json: String) {
        self.add(name, json, ItemKind::Scene, LibrarySource::LocalFile);
    }

    /// A user project to keep things in: while the Demo is shown a new
    /// "Untitled project" starts (empty).
    pub fn ensure_project(&self) {
        if self.current_id.get_untracked() == DEMO_ID {
            let base = self.names.get_untracked().0;
            let p = Project::new(&projects::unique_name(&base, &self.taken_names()), now());
            self.start(p);
        }
    }

    /// Save a floor (JSON `FloorDesign`) in the current project; the same
    /// floor again replaces it.
    pub fn put_floor(&self, name: &str, json: String) {
        self.ensure_project();
        let current = self.current_id.get_untracked();
        let item = ProjectItem::new(name, json, ItemKind::Floor, LibrarySource::LocalFile, now());
        self.update_project(&current, true, |p| p.add(item));
    }

    /// The floors of the current project: (item id, name, JSON).
    pub fn floors(&self) -> Vec<(String, String, String)> {
        self.with_current(|p| {
            p.items
                .iter()
                .filter(|i| i.kind == ItemKind::Floor)
                .map(|i| (i.id.clone(), i.name.clone(), i.content.clone()))
                .collect()
        })
        .unwrap_or_default()
    }

    /// The luminaires of the current project: (item id, name).
    pub fn luminaire_items(&self) -> Vec<(String, String)> {
        self.with_current(|p| {
            p.items
                .iter()
                .filter(|i| i.kind == ItemKind::Luminaire && !i.is_spectrum())
                .map(|i| (i.id.clone(), i.name.clone()))
                .collect()
        })
        .unwrap_or_default()
    }

    /// The scene item `scene-<doc id>` is in the current project (untracked).
    pub fn has_scene(&self, doc_id: &str) -> bool {
        let id = format!("scene-{doc_id}");
        self.with_current_untracked(|p| p.items.iter().any(|i| i.id == id))
            .unwrap_or(false)
    }

    /// The demo sensors in the current project (the Demo has them already).
    pub fn add_demo_sensors(&self) {
        if self.current_id.get_untracked() == DEMO_ID {
            return;
        }
        for d in demo_sensors().into_iter().rev() {
            if let Some(content) = demo_sensor_text(&d.name) {
                self.add(&d.name, content, ItemKind::Sensor, LibrarySource::Template);
            }
        }
    }

    pub fn remove(&self, id: &str) {
        let id = id.to_string();
        self.mutate(|p| p.remove(&id));
    }

    /// Remove every luminaire of the current project (sensors stay).
    pub fn remove_luminaires(&self) {
        self.mutate(|p| p.items.retain(|i| i.kind != ItemKind::Luminaire));
    }

    pub fn switch(&self, id: &str) {
        crate::shell::projects::choose(*self, id);
    }

    /// Close "All projects" once the click that asks for it is over: its
    /// boxes carry click listeners, and removing them while the click still
    /// bubbles up to them throws "closure invoked … after being dropped".
    pub fn close_overview(&self) {
        let o = self.overview;
        set_timeout(move || o.set(false), std::time::Duration::ZERO);
    }

    /// The user picked a project: show it and open its luminaire.
    pub fn choose(&self, id: &str) {
        if self.current_id.get_untracked() != id {
            self.switch(id);
            self.request_open();
        }
    }

    pub fn new_project(&self) {
        let base = self.names.get_untracked().0;
        self.start(Project::new(
            &projects::unique_name(&base, &self.taken_names()),
            now(),
        ));
    }

    pub fn rename(&self, name: &str) {
        let name = name.trim().to_string();
        if !name.is_empty() {
            self.mutate(|p| p.name = name);
        }
    }

    /// A copy of the current project under "`name` copy".
    pub fn save_as_copy(&self) {
        let Some(p) = self.with_current_untracked(|p| p.clone()) else {
            return;
        };
        let suffix = self.names.get_untracked().2;
        let name = projects::unique_name(&format!("{} {suffix}", p.name), &self.taken_names());
        self.start(p.duplicate(&name, now()));
    }

    fn with_current_untracked<R>(&self, f: impl FnOnce(&Project) -> R) -> Option<R> {
        let id = self.current_id.get_untracked();
        self.projects
            .with_untracked(|v| v.iter().find(|p| p.id == id).map(f))
    }

    /// Delete the current project and show the Demo.
    pub fn delete_current(&self) {
        let id = self.current_id.get_untracked();
        if id == DEMO_ID {
            return;
        }
        crate::shell::projects::delete(*self, &id);
    }

    /// A stored project by id (untracked).
    pub fn project(&self, id: &str) -> Option<Project> {
        self.projects
            .with_untracked(|v| v.iter().find(|p| p.id == id).cloned())
    }

    /// Open a project from a link payload as a new project in this
    /// browser; its name on success.
    pub fn import_shared(&self, payload: &str) -> Result<String, String> {
        let mut p = projects::from_share_payload(payload, now())?;
        p.name = projects::unique_name(&p.name, &self.taken_names());
        let name = p.name.clone();
        self.start(p);
        self.request_open();
        Ok(name)
    }

    /// Download the current project as a project file.
    pub fn export_current(&self) {
        self.export_current_with(true);
    }

    /// Saved Light scenes in the current project.
    pub fn scene_count(&self) -> usize {
        let id = self.current_id.get();
        self.projects.with(|v| {
            v.iter()
                .find(|p| p.id == id)
                .map_or(0, |p| p.scenes().count())
        })
    }

    /// Download the current project, with or without its saved scenes.
    pub fn export_current_with(&self, scenes: bool) {
        if let Some((name, json)) =
            self.with_current_untracked(|p| (p.name.clone(), projects::export_json_with(p, scenes)))
        {
            let safe: String = name
                .chars()
                .map(|c| {
                    if c.is_alphanumeric() || c == '-' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            super::file_handler::download_file(
                &eulumdat_app::config::get().project_file(&safe),
                &json,
                "application/json",
            );
        }
    }

    /// Open a project file as a new project, with the luminaire that was
    /// open when it was saved.
    pub fn import_text(&self, text: &str) -> Result<(), String> {
        let mut p = projects::import_json(text, now())?;
        p.name = projects::unique_name(&p.name, &self.taken_names());
        self.start(p);
        self.request_open();
        Ok(())
    }

    /// Ids of the sensors shown (tracked): what `sensor_files` depends on.
    pub fn sensor_key(&self) -> (bool, Vec<String>) {
        if self.is_demo() {
            (true, Vec::new())
        } else {
            (
                false,
                self.with_current(|p| p.sensors().map(|i| i.id.clone()).collect())
                    .unwrap_or_default(),
            )
        }
    }

    /// The sensors of the current project, parsed (untracked). Names are
    /// made unique ("name (2)"): the pickers select by name.
    pub fn sensor_files(&self) -> Vec<SensorFile> {
        if self.current_id.get_untracked() == DEMO_ID {
            return demo_sensors();
        }
        self.with_current_untracked(|p| {
            unique_sensor_names(p)
                .into_iter()
                .filter_map(|(name, i)| {
                    SensorFile::from_bytes(&name, i.sensor_content_type(), i.content.as_bytes())
                })
                .collect()
        })
        .unwrap_or_default()
    }

    /// (shown name, item id) of the current project's sensors (tracked;
    /// empty for the Demo, whose sensors cannot be removed).
    pub fn sensor_item_ids(&self) -> Vec<(String, String)> {
        self.with_current(|p| {
            unique_sensor_names(p)
                .into_iter()
                .map(|(name, i)| (name, i.id.clone()))
                .collect()
        })
        .unwrap_or_default()
    }

    /// Luminaires, sensors and saved Light scenes of the current project
    /// with their kind (tracked): the Demo lists the bundled templates and
    /// the demo sensors.
    /// Sensor names are the ones of the app's sensor list.
    pub fn entries(&self) -> Vec<ProjectEntry> {
        if self.is_demo() {
            let mut v: Vec<ProjectEntry> = super::templates::ALL_TEMPLATES
                .iter()
                .enumerate()
                .map(|(i, t)| ProjectEntry {
                    name: t.name.to_string(),
                    kind: ItemKind::Luminaire,
                    source: EntrySource::Template(i),
                })
                .collect();
            v.extend(demo_sensors().into_iter().map(|d| ProjectEntry {
                name: d.name,
                kind: ItemKind::Sensor,
                source: EntrySource::DemoSensor,
            }));
            return v;
        }
        self.with_current(|p| {
            let mut v: Vec<ProjectEntry> = p
                .luminaires()
                .map(|i| ProjectEntry {
                    name: i.name.clone(),
                    kind: ItemKind::Luminaire,
                    source: EntrySource::Item(i.id.clone()),
                })
                .collect();
            v.extend(
                unique_sensor_names(p)
                    .into_iter()
                    .map(|(name, i)| ProjectEntry {
                        name,
                        kind: ItemKind::Sensor,
                        source: EntrySource::Item(i.id.clone()),
                    }),
            );
            v.extend(p.scenes().map(|i| ProjectEntry {
                name: i.name.clone(),
                kind: ItemKind::Scene,
                source: EntrySource::Item(i.id.clone()),
            }));
            v.extend(p.floors().map(|i| ProjectEntry {
                name: i.name.clone(),
                kind: ItemKind::Floor,
                source: EntrySource::Item(i.id.clone()),
            }));
            v
        })
        .unwrap_or_default()
    }

    /// A stored item of the current project (untracked).
    pub fn item(&self, id: &str) -> Option<ProjectItem> {
        self.with_current_untracked(|p| p.items.iter().find(|i| i.id == id).cloned())
            .flatten()
    }

    /// Short list for the project selector (tracked).
    /// Read a stored project (tracked).
    pub fn with_project<R>(&self, id: &str, f: impl FnOnce(&Project) -> R) -> Option<R> {
        self.projects.with(|v| v.iter().find(|p| p.id == id).map(f))
    }

    /// Add an item to stored project `project` (not opened).
    pub fn add_to(&self, project: &str, item: ProjectItem) {
        self.update_project(project, true, |p| p.add(item));
    }

    pub fn rename_item(&self, project: &str, item: &str, name: &str) {
        let (item, name) = (item.to_string(), name.to_string());
        self.update_project(project, true, |p| {
            p.rename_item(&item, &name);
        });
    }

    pub fn remove_item(&self, project: &str, item: &str) {
        let item = item.to_string();
        self.update_project(project, true, |p| p.remove(&item));
    }

    /// Attach a spectrum (file name, text) to luminaire `item` of stored
    /// project `project`; reopens it when the editor shows it.
    pub fn attach_spectrum_to(&self, project: &str, item: &str, name: &str, text: &str) {
        let spectrum = crate::projects::AttachedSpectrum {
            name: name.to_string(),
            text: text.to_string(),
        };
        let id = item.to_string();
        self.update_project(project, true, |p| {
            p.attach_spectrum(&id, spectrum);
        });
        self.reopen_if_shown(project, item);
    }

    pub fn detach_spectrum(&self, project: &str, item: &str) {
        let id = item.to_string();
        self.update_project(project, true, |p| {
            p.detach_spectrum(&id);
        });
        self.reopen_if_shown(project, item);
    }

    /// The editor shows luminaire `item` of `project`: open it again so a
    /// changed spectrum takes effect.
    fn reopen_if_shown(&self, project: &str, item: &str) {
        if self.current_id.get_untracked() == project
            && self.active_id_untracked().as_deref() == Some(item)
        {
            self.request_open();
        }
    }

    /// Keep a datasheet PDF or chart picture in the current project (not
    /// in the Demo: no project is started just for it). Returns the item id.
    pub fn keep_document(&self, name: &str, bytes: &[u8]) -> Option<String> {
        let current = self.current_id.get_untracked();
        if current == DEMO_ID || bytes.len() > crate::projects::DOCUMENT_MAX_BYTES {
            return None;
        }
        let item = ProjectItem::document(name, bytes, now());
        let id = item.id.clone();
        self.add_to(&current, item);
        Some(id)
    }

    pub fn metas(&self) -> Vec<ProjectMeta> {
        self.projects
            .with(|v| v.iter().map(ProjectMeta::from).collect())
    }
}

/// Where a project entry comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum EntrySource {
    /// Bundled template (index in `templates::ALL_TEMPLATES`), Demo project.
    Template(usize),
    /// A demo sensor (Demo project; in the app's sensor list by name).
    DemoSensor,
    /// A stored item of a user project (item id).
    Item(String),
}

/// One luminaire or sensor of the current project, flagged with its kind:
/// opening it needs no detection.
#[derive(Clone, Debug, PartialEq)]
pub struct ProjectEntry {
    pub name: String,
    pub kind: ItemKind,
    pub source: EntrySource,
}

/// The project's sensors with names made unique: a second file of the same
/// name (different content) is shown as "name (2)".
fn unique_sensor_names(p: &Project) -> Vec<(String, &ProjectItem)> {
    let mut seen: Vec<String> = Vec::new();
    p.sensors()
        .map(|i| {
            let mut name = i.name.clone();
            let mut n = 2;
            while seen.contains(&name) {
                name = format!("{} ({n})", i.name);
                n += 1;
            }
            seen.push(name.clone());
            (name, i)
        })
        .collect()
}

/// Text of a demo sensor (for adding it to a project).
fn demo_sensor_text(name: &str) -> Option<String> {
    super::sensor_view::demo_sensor_sources()
        .into_iter()
        .find(|(n, _)| *n == name)
        .map(|(_, bytes)| String::from_utf8_lossy(bytes).into_owned())
}
