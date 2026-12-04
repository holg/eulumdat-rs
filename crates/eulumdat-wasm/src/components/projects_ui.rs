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

use super::sensor_view::{demo_sensors, SensorFile, SensorFiles};
use crate::i18n::use_locale;
use crate::library::LibrarySource;
use crate::projects::{self, ItemKind, Project, ProjectItem, ProjectMeta, DEMO_ID};

thread_local! {
    static CTX: Cell<Option<ProjectsCtx>> = const { Cell::new(None) };
    /// The app's projects as mirrored last (their revision).
    static MIRRORED: Cell<Option<u64>> = const { Cell::new(None) };
    /// Told of the app's changes for as long as the page lives.
    static WATCH: std::cell::RefCell<Option<eulumdat_app::app::Watch>> =
        const { std::cell::RefCell::new(None) };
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
        #[cfg(target_arch = "wasm32")]
        eulumdat_app::projects::set_clock(js_sys::Date::now);
        // the app's projects change elsewhere too (shared screens): follow
        let app = crate::shell::app();
        let watch = app.watch(move || {
            set_timeout(move || ctx.refresh(), std::time::Duration::ZERO);
        });
        WATCH.with(|w| *w.borrow_mut() = Some(watch));
        // a new project is called in the user's language
        Effect::new(move |_| {
            let untitled = ctx.names.get().0;
            let app = crate::shell::app();
            if app.read(|s| s.projects.untitled != untitled) {
                app.update(|s| s.projects.untitled = untitled);
            }
        });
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
            // Files opened while loading went into the app's projects (not
            // stored yet): they join the stored ones.
            let app = crate::shell::app();
            let (early, early_current) = app.read(|s| {
                (
                    s.projects.list().to_vec(),
                    s.projects.current_id().to_string(),
                )
            });
            for p in early {
                if !stored.iter().any(|x| x.id == p.id) {
                    projects::save(&p).await;
                    stored.push(p);
                }
            }
            stored.sort_by(|a, b| b.modified_at.total_cmp(&a.modified_at));
            // Nothing opened while loading: show the stored current project
            // and its luminaire.
            let still_demo = early_current == DEMO_ID;
            let current = if still_demo {
                start.filter(|id| stored.iter().any(|p| &p.id == id))
            } else {
                Some(early_current)
            };
            let mut kept = eulumdat_app::projects::Projects::kept_in(std::sync::Arc::new(
                projects::WebStorage::new(stored, current),
            ));
            kept.untitled = ctx.names.get_untracked().0;
            app.update(|s| {
                s.projects = kept;
                s.keeps_projects = true;
            });
            MIRRORED.with(|m| m.set(None));
            ctx.refresh();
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
        if id == DEMO_ID {
            return;
        }
        crate::shell::app().update(|s| {
            s.projects.edit(id, touch, f);
        });
        self.refresh();
    }

    /// The signals follow the app's projects (when they changed).
    pub fn refresh(&self) {
        let app = crate::shell::app();
        let rev = app.read(|s| s.projects.rev());
        if MIRRORED.with(|m| m.get()) == Some(rev) {
            return;
        }
        MIRRORED.with(|m| m.set(Some(rev)));
        let (list, current) = app.read(|s| {
            (
                s.projects.list().to_vec(),
                s.projects.current_id().to_string(),
            )
        });
        let _ = self.projects.try_set(list);
        if self.current_id.try_get_untracked().as_deref() != Some(current.as_str()) {
            let _ = self.current_id.try_set(current);
        }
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
        crate::shell::app().update(|s| {
            s.projects.start(p);
        });
        self.refresh();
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
        crate::shell::app().update(|s| {
            s.projects.choose(id);
        });
        self.refresh();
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
        crate::shell::app().update(|s| {
            s.projects.delete(&id);
        });
        self.refresh();
    }

    /// A stored project by id (untracked).
    pub fn project(&self, id: &str) -> Option<Project> {
        self.projects
            .with_untracked(|v| v.iter().find(|p| p.id == id).cloned())
    }

    /// Rename the stored project `id` (empty names are ignored).
    pub fn rename_project(&self, id: &str, name: &str) {
        let name = name.trim().to_string();
        if !name.is_empty() {
            self.update_project(id, true, |p| p.name = name);
        }
    }

    /// A copy of the stored project `id` ("`name` copy"), shown at once.
    pub fn duplicate_project(&self, id: &str) {
        let Some(p) = self.project(id) else {
            return;
        };
        let suffix = self.names.get_untracked().2;
        let name = projects::unique_name(&format!("{} {suffix}", p.name), &self.taken_names());
        self.start(p.duplicate(&name, now()));
        self.request_open();
    }

    /// Delete the stored project `id`; the Demo is shown when it was open.
    pub fn delete_project(&self, id: &str) {
        if id == DEMO_ID {
            return;
        }
        crate::shell::app().update(|s| {
            s.projects.delete(id);
        });
        self.refresh();
    }

    /// File name and JSON of the stored project `id` as a project file.
    fn project_file(&self, id: &str) -> Option<(String, String)> {
        let p = self.project(id)?;
        let safe: String = p
            .name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        Some((
            format!("{safe}{}", projects::FILE_SUFFIX),
            projects::export_json(&p),
        ))
    }

    /// Download the stored project `id` as a project file.
    pub fn export_project(&self, id: &str) {
        if let Some((name, json)) = self.project_file(id) {
            super::file_handler::download_file(&name, &json, "application/json");
        }
    }

    /// Hand the project file of `id` to the system's share sheet (AirDrop,
    /// mail, messages); where the browser cannot share files it is
    /// downloaded and the overview shows `fallback_note`.
    pub fn share_project_file(&self, id: &str, fallback_note: String) {
        let Some((name, json)) = self.project_file(id) else {
            return;
        };
        let ctx = *self;
        wasm_bindgen_futures::spawn_local(async move {
            if !share_file(&name, &json).await {
                super::file_handler::download_file(&name, &json, "application/json");
                ctx.notice.set(Some(fallback_note));
            }
        });
    }

    /// A link that carries the stored project `id` (after `#`, never sent
    /// to a server), or its size in kB when it is too large for a link.
    pub fn share_link(&self, id: &str) -> Result<String, usize> {
        let p = self.project(id).ok_or(0usize)?;
        let payload = projects::share_payload(&p);
        if payload.len() > projects::SHARE_LINK_MAX_CHARS {
            return Err(payload.len().div_ceil(1024));
        }
        let base = web_sys::window()
            .and_then(|w| {
                let l = w.location();
                Some(format!("{}{}", l.origin().ok()?, l.pathname().ok()?))
            })
            .unwrap_or_default();
        Ok(format!("{base}#{}={payload}", projects::SHARE_LINK_KEY))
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
                &format!("{safe}{}", projects::FILE_SUFFIX),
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

/// Selection state of the dashboard's sensor rows (shared with the
/// dashboard sidebar's compare button).
#[derive(Clone, Copy)]
pub struct SensorSelection {
    pub selected: RwSignal<Option<String>>,
    pub expanded: RwSignal<Option<String>>,
    pub compare: RwSignal<Option<String>>,
}

impl SensorSelection {
    pub fn new() -> Self {
        Self {
            selected: RwSignal::new(None),
            expanded: RwSignal::new(None),
            compare: RwSignal::new(None),
        }
    }

    /// (A, B) when two different sensors are marked (tracked).
    pub fn pair(&self) -> Option<(String, String)> {
        match (self.selected.get(), self.compare.get()) {
            (Some(a), Some(b)) if a != b => Some((a, b)),
            _ => None,
        }
    }
}

impl Default for SensorSelection {
    fn default() -> Self {
        Self::new()
    }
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

/// The system share sheet with one file (`navigator.share({files})`);
/// false when the browser cannot share files.
async fn share_file(name: &str, json: &str) -> bool {
    use wasm_bindgen::JsCast;
    let Some(window) = web_sys::window() else {
        return false;
    };
    let nav = window.navigator();
    let get = |o: &wasm_bindgen::JsValue, k: &str| js_sys::Reflect::get(o, &k.into()).ok();
    let (Some(can), Some(share)) = (
        get(&nav, "canShare").and_then(|f| f.dyn_into::<js_sys::Function>().ok()),
        get(&nav, "share").and_then(|f| f.dyn_into::<js_sys::Function>().ok()),
    ) else {
        return false;
    };
    let opts = web_sys::FilePropertyBag::new();
    opts.set_type("application/json");
    let parts = js_sys::Array::of1(&json.into());
    let Ok(file) = web_sys::File::new_with_str_sequence_and_options(&parts, name, &opts) else {
        return false;
    };
    let data = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&data, &"files".into(), &js_sys::Array::of1(&file));
    let _ = js_sys::Reflect::set(&data, &"title".into(), &name.into());
    if !can
        .call1(&nav, &data)
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        return false;
    }
    match share.call1(&nav, &data) {
        // the user may cancel the sheet: that is not a failure
        Ok(p) => {
            let _ = wasm_bindgen_futures::JsFuture::from(js_sys::Promise::from(p)).await;
            true
        }
        Err(_) => false,
    }
}

/// Text of a demo sensor (for adding it to a project).
fn demo_sensor_text(name: &str) -> Option<String> {
    super::sensor_view::demo_sensor_sources()
        .into_iter()
        .find(|(n, _)| *n == name)
        .map(|(_, bytes)| String::from_utf8_lossy(bytes).into_owned())
}

/// Project selector and actions above the dashboard table.
#[component]
pub fn ProjectBar() -> impl IntoView {
    let locale = use_locale();
    let Some(ctx) = ctx() else {
        return ().into_any();
    };
    let confirm_delete = RwSignal::new(false);
    let import_error = RwSignal::new(None::<String>);
    let import_ref = NodeRef::<leptos::html::Input>::new();
    let on_import = move |_| {
        let Some(input) = import_ref.get() else {
            return;
        };
        let Some(file) = input.files().and_then(|l| l.get(0)) else {
            return;
        };
        input.set_value("");
        let name = file.name();
        wasm_bindgen_futures::spawn_local(async move {
            let text = gloo_file::futures::read_as_text(&file.into())
                .await
                .unwrap_or_default();
            if ctx.import_text(&text).is_err() {
                let tpl = locale
                    .get_untracked()
                    .dashboard
                    .projects
                    .import_error
                    .clone();
                import_error.set(Some(tpl.replace("{name}", &name)));
            } else {
                import_error.set(None);
            }
        });
    };

    view! {
        <div class="project-bar">
            <span class="project-label">{move || format!("📁 {}", locale.get().dashboard.projects.project)}</span>
            <select class="project-select" on:change=move |ev| {
                confirm_delete.set(false);
                ctx.choose(&event_target_value(&ev));
            }>
                <option value=DEMO_ID selected=move || ctx.is_demo()>
                    {move || locale.get().dashboard.projects.demo.clone()}
                </option>
                {move || ctx.metas().into_iter().map(|m| {
                    let id = m.id.clone();
                    let counts = locale.get().dashboard.projects.counts
                        .replace("{l}", &m.luminaires.to_string())
                        .replace("{s}", &m.sensors.to_string());
                    view! {
                        <option value=m.id.clone() selected=move || ctx.current_id.get() == id>
                            {format!("{} ({counts})", m.name)}
                        </option>
                    }
                }).collect_view()}
            </select>
            {move || (!ctx.is_demo()).then(|| view! {
                <input class="project-name" type="text"
                    title=move || locale.get().dashboard.projects.name_hint.clone()
                    prop:value=move || ctx.current_name().unwrap_or_default()
                    on:change=move |ev| ctx.rename(&event_target_value(&ev))
                />
            })}
            <button class="project-btn project-overview-btn" on:click=move |_| ctx.overview.set(true)>
                {move || format!("🗂 {}", locale.get().dashboard.projects_overview.all_projects)}
            </button>
            <button class="project-btn" on:click=move |_| ctx.new_project()>
                {move || format!("＋ {}", locale.get().dashboard.projects.new)}
            </button>
            {move || (!ctx.is_demo()).then(|| view! {
                <button class="project-btn" on:click=move |_| ctx.save_as_copy()>
                    {move || locale.get().dashboard.projects.save_as.clone()}
                </button>
                <button class="project-btn" on:click=move |_| ctx.export_current()>
                    {move || format!("⬇ {}", locale.get().dashboard.projects.export)}
                </button>
            })}
            <label class="project-btn">
                {move || format!("⬆ {}", locale.get().dashboard.projects.import)}
                <input type="file" accept=".json" style="display:none" node_ref=import_ref on:change=on_import/>
            </label>
            {move || (!ctx.is_demo()).then(|| view! {
                <button class=move || if confirm_delete.get() { "project-btn danger" } else { "project-btn" }
                    on:click=move |_| {
                        if confirm_delete.get_untracked() {
                            confirm_delete.set(false);
                            ctx.delete_current();
                        } else {
                            confirm_delete.set(true);
                        }
                    }
                >{move || {
                    let l = locale.get();
                    if confirm_delete.get() {
                        l.dashboard.projects.confirm_delete
                            .replace("{name}", &ctx.current_name().unwrap_or_default())
                    } else {
                        format!("🗑 {}", l.dashboard.projects.delete)
                    }
                }}</button>
            })}
        </div>
        {move || import_error.get().map(|e| view! { <p class="project-note project-error">{format!("⚠ {e}")}</p> })}
        {move || {
            let l = locale.get();
            if ctx.is_demo() {
                Some(view! { <p class="project-note">{l.dashboard.projects.demo_note.clone()}</p> }.into_any())
            } else if ctx.with_current(|p| p.items.is_empty()).unwrap_or(false) {
                Some(view! { <p class="project-note">{l.dashboard.projects.empty.clone()}</p> }.into_any())
            } else {
                None
            }
        }}
    }
    .into_any()
}

/// The sensors of the current project as dashboard rows, like the
/// luminaire rows: a click selects a sensor and opens its diagrams below
/// the row (click again to fold), Ctrl/⌘ + click marks a second sensor, and
/// "Compare" opens both in the Compare tab.
#[component]
pub fn SensorRows(
    /// Open the full sensor page (index in the app's sensor list).
    on_open: Callback<usize>,
    /// Compare two sensors (names in the app's sensor list).
    on_compare: Callback<(String, String)>,
    /// Selection, shared with the dashboard (sidebar compare button).
    sel: SensorSelection,
    /// A sensor row was clicked (the dashboard tracks which list was used
    /// last, for its compare button).
    #[prop(optional)]
    on_touch: Option<Callback<()>>,
) -> impl IntoView {
    let locale = use_locale();
    let files = use_context::<SensorFiles>()
        .map(|f| f.0)
        .unwrap_or_else(|| RwSignal::new(Vec::new()));
    let ctx = ctx();
    let (selected, expanded, compare) = (sel.selected, sel.expanded, sel.compare);
    // Choices of a project that was left are dropped.
    Effect::new(move |_| {
        let names: Vec<String> = files.with(|v| v.iter().map(|f| f.name.clone()).collect());
        for sig in [selected, expanded, compare] {
            if sig.get_untracked().is_some_and(|n| !names.contains(&n)) {
                sig.set(None);
            }
        }
    });
    let pair = Memo::new(move |_| sel.pair());

    move || {
        let list = files.get();
        if list.is_empty() {
            return None;
        }
        let l = locale.get();
        let p = l.dashboard.projects.clone();
        let ids = ctx.map(|c| c.sensor_item_ids()).unwrap_or_default();
        let rows = list
            .into_iter()
            .enumerate()
            .map(|(i, f)| {
                let core = f.data.to_core();
                let h = core.default_height();
                let range = core
                    .areas(h, false)
                    .into_iter()
                    .filter(|a| a.detected())
                    .map(|a| a.max_range())
                    .fold(0.0, f64::max);
                let kind = if core.is_sensxml() {
                    p.sensxml.clone()
                } else {
                    p.sensor_ldt.clone()
                };
                let info = if range > 0.0 {
                    p.range
                        .replace("{r}", &format!("{range:.1}"))
                        .replace("{h}", &format!("{h:.1}"))
                } else {
                    String::new()
                };
                let remove_id = ids
                    .iter()
                    .find(|(n, _)| *n == f.name)
                    .map(|(_, id)| id.clone());
                let remove_title = p.remove.clone();
                let name = f.name.clone();
                let (n1, n2, n3, n4, n5) =
                    (name.clone(), name.clone(), name.clone(), name.clone(), name.clone());
                view! {
                    <div
                        class=move || {
                            let mut c = String::from("sensor-row");
                            if selected.get().as_deref() == Some(n1.as_str()) {
                                c.push_str(" selected");
                            }
                            if compare.get().as_deref() == Some(n1.as_str()) {
                                c.push_str(" compare-target");
                            }
                            c
                        }
                        on:click=move |ev: leptos::ev::MouseEvent| {
                            if let Some(t) = on_touch {
                                t.run(());
                            }
                            if ev.ctrl_key() || ev.meta_key() {
                                let again = compare.get_untracked().as_deref() == Some(n2.as_str());
                                compare.set(if again { None } else { Some(n2.clone()) });
                            } else if selected.get_untracked().as_deref() == Some(n2.as_str()) {
                                let open = expanded.get_untracked().as_deref() == Some(n2.as_str());
                                expanded.set(if open { None } else { Some(n2.clone()) });
                            } else {
                                selected.set(Some(n2.clone()));
                                expanded.set(Some(n2.clone()));
                            }
                        }
                    >
                        <span class=move || if expanded.get().as_deref() == Some(n3.as_str()) { "expand-arrow open" } else { "expand-arrow" }>"▶"</span>
                        <span class="sensor-row-icon">"📡"</span>
                        <span class="sensor-row-name">{f.name.clone()}</span>
                        <span class="sensor-row-kind">{kind}</span>
                        <span class="sensor-row-info">{info}</span>
                        {remove_id.map(|id| view! {
                            <button class="library-remove-btn" title=remove_title
                                on:click=move |ev| {
                                    ev.stop_propagation();
                                    if let Some(c) = ctx {
                                        c.remove(&id);
                                    }
                                }
                            >"×"</button>
                        })}
                    </div>
                    {move || (expanded.get().as_deref() == Some(n4.as_str())).then(|| {
                        let data = files.with_untracked(|v| v.iter().find(|x| x.name == n5).map(|x| x.data.clone()));
                        data.map(|d| view! { <SensorDetail data=d index=i on_open=on_open/> })
                    })}
                }
            })
            .collect_view();
        let count = files.with(|v| v.len());
        Some(view! {
            <div class="dashboard-sensors">
                <div class="dashboard-sensors-head">
                    <h4>{format!("📡 {} ({count})", p.sensors_title)}</h4>
                    <span class="dashboard-hint">{p.compare_hint.clone()}</span>
                    {move || pair.get().map(|(a, b)| {
                        let label = locale.get().dashboard.projects.compare_selected
                            .replace("{a}", &a)
                            .replace("{b}", &b);
                        view! {
                            <button class="project-btn sensor-compare-btn"
                                on:click=move |_| on_compare.run((a.clone(), b.clone()))
                            >{label}</button>
                        }
                    })}
                </div>
                {rows}
            </div>
        })
    }
}

/// Diagrams and numbers of one sensor below its dashboard row: detection
/// areas at the reference height, polar and cartesian of the walking
/// volume (ranges in m), a table per motion type.
#[component]
fn SensorDetail(
    data: super::sensor_view::SensorData,
    index: usize,
    on_open: Callback<usize>,
) -> impl IntoView {
    use eulumdat::diagram::SvgTheme;
    use eulumdat::sensor::{diagrams, Motion, SensorDiagram};
    let locale = use_locale();
    let core = data.to_core();
    let h = core.default_height();
    let volume = core.motion_volume(Motion::Tangential, false);
    move || {
        let l = locale.get();
        let ls = l.ui.sensor.clone();
        let theme = diagrams::sensor_theme(&SvgTheme::css_variables_with_locale(&l));
        let label = |m: Motion| super::zonal_sensors::motion_label(&ls, m);
        let plan = core.plan_svg_with_labels(h, false, 340.0, &theme, &label);
        let (polar, cart) = match &volume {
            Some(v) => (
                diagrams::render(v, SensorDiagram::Polar, 340.0, 340.0, h, &theme),
                diagrams::render(v, SensorDiagram::Cartesian, 420.0, 300.0, h, &theme),
            ),
            None => (String::new(), String::new()),
        };
        let rows = core
            .areas(h, false)
            .into_iter()
            .map(|a| {
                let q = match a.quality {
                    Some(eulumdat::sensor::Quality::Interpolated) => " (i)",
                    Some(eulumdat::sensor::Quality::Extrapolated) => " (e)",
                    _ => "",
                };
                view! {
                    <tr>
                        <td>{label(a.motion)}</td>
                        <td>{if a.detected() { format!("{:.2} m{q}", a.max_range()) } else { ls.not_detected.clone() }}</td>
                        <td>{if a.detected() { format!("{:.1} m²", a.area_m2()) } else { "–".into() }}</td>
                        <td>{if a.detected() { format!("{:.2} m", a.diameter()) } else { "–".into() }}</td>
                    </tr>
                }
            })
            .collect_view();
        view! {
            <div class="luminaire-detail sensor-detail">
                <div class="detail-diagram">
                    <h4>{format!("{} · {h:.1} m", ls.view_plan)}</h4>
                    <div class="sensor-detail-svg" inner_html=plan></div>
                </div>
                {(!polar.is_empty()).then(|| view! {
                    <div class="detail-diagram">
                        <h4>{format!("{} · {}", ls.view_polar, label(Motion::Tangential))}</h4>
                        <div class="sensor-detail-svg" inner_html=polar.clone()></div>
                    </div>
                })}
                {(!cart.is_empty()).then(|| view! {
                    <div class="detail-diagram">
                        <h4>{ls.view_cartesian.clone()}</h4>
                        <div class="sensor-detail-svg" inner_html=cart.clone()></div>
                    </div>
                })}
                <div class="detail-diagram sensor-detail-table">
                    <table class="area-stats-table">
                        <thead><tr>
                            <th>{ls.motion.clone()}</th>
                            <th>{ls.max_range.clone()}</th>
                            <th>{ls.area.clone()}</th>
                            <th>{ls.diameter.clone()}</th>
                        </tr></thead>
                        <tbody>{rows}</tbody>
                    </table>
                    <button class="project-btn" on:click=move |_| on_open.run(index)>
                        {format!("📡 {}", l.dashboard.projects.open_sensor)}
                    </button>
                </div>
            </div>
        }
    }
}

/// "YYYY-MM-DD HH:MM" of a `Date.now()` time, local time.
fn local_time(ms: f64) -> String {
    let d = js_sys::Date::new(&ms.into());
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        d.get_full_year(),
        d.get_month() + 1,
        d.get_date(),
        d.get_hours(),
        d.get_minutes()
    )
}

/// "All projects": every project of this browser in one table (rename in
/// place, open, duplicate, download, share as a file or a link, delete),
/// plus a new project and opening a project file. Mounted once by `App`,
/// shown while `ProjectsCtx::overview` is set.
#[component]
pub fn ProjectsOverview() -> impl IntoView {
    let locale = use_locale();
    let Some(ctx) = ctx() else {
        return ().into_any();
    };
    let confirm = RwSignal::new(None::<String>);
    let import_ref = NodeRef::<leptos::html::Input>::new();
    let close = move || {
        ctx.close_overview();
        ctx.notice.set(None);
        confirm.set(None);
    };
    let on_import = move |_| {
        let Some(input) = import_ref.get() else {
            return;
        };
        let Some(file) = input.files().and_then(|l| l.get(0)) else {
            return;
        };
        input.set_value("");
        let name = file.name();
        let err = locale.get_untracked().dashboard.projects.import_error;
        wasm_bindgen_futures::spawn_local(async move {
            let text = gloo_file::futures::read_as_text(&file.into())
                .await
                .unwrap_or_default();
            if ctx.import_text(&text).is_err() {
                ctx.notice.set(Some(err.replace("{name}", &name)));
            }
        });
    };
    let copy_link = move |id: String, name: String| {
        let t = locale.get_untracked().dashboard.projects_overview;
        match ctx.share_link(&id) {
            Ok(url) => {
                ctx.notice.set(Some(t.link_copied.replace("{name}", &name)));
                // no clipboard (not allowed here): show the link to copy by hand
                super::file_handler::copy_text(url, move |u| ctx.notice.set(Some(u)));
            }
            Err(kb) => ctx.notice.set(Some(
                t.link_too_big
                    .replace("{name}", &name)
                    .replace("{kb}", &kb.to_string()),
            )),
        }
    };

    view! {
        // the overlay and its box live as long as the overview is open; what
        // is inside them is drawn anew (a click inside must not remove the
        // boxes it still bubbles through)
        {move || ctx.overview.get().then(|| view! {
            <div class="modal-overlay projects-overview"
                style=move || format!("align-items: flex-start; overflow-y: auto; padding: {} 12px;", if ctx.editing.get().is_some() { "4vh" } else { "6vh" })
                on:click=move |_| close()>
                <div class="modal-content"
                    style=move || format!("max-width: {}px; width: 96vw;", if ctx.editing.get().is_some() { 1100 } else { 980 })
                    on:click=|ev| ev.stop_propagation()>
        {move || {
            // one project's contents
            if let Some(id) = ctx.editing.get() {
                return view! { <super::project_editor::ProjectEditor project=id /> }.into_any();
            }
            let l = locale.get();
            let t = l.dashboard.projects_overview.clone();
            let metas = ctx.metas();
            let current = ctx.current_id.get();
            let is_demo = current == DEMO_ID;
            view! {
                        <div style="display: flex; justify-content: space-between; align-items: center; gap: 12px;">
                            <h3 style="margin: 0;">{format!("🗂 {}", t.title)}</h3>
                            <button class="btn btn-secondary" on:click=move |_| close()>{t.close.clone()}</button>
                        </div>
                        <p class="project-note" style="margin: 6px 0 10px;">{t.note.clone()}</p>
                        {move || ctx.notice.get().map(|n| view! {
                            <p class="projects-overview-notice" style="margin: 0 0 10px; padding: 6px 10px; border-radius: 6px; background: var(--bg-tertiary, rgba(127,127,127,0.12));">{n}</p>
                        })}
                        <div style="overflow-x: auto;">
                        <table class="projects-overview-table" style="width: 100%; border-collapse: collapse; font-size: 0.9rem;">
                            <thead>
                                <tr style="text-align: left; border-bottom: 1px solid var(--border, #30363d);">
                                    <th style="padding: 6px;">{t.col_name.clone()}</th>
                                    <th style="padding: 6px;">{t.col_contents.clone()}</th>
                                    <th style="padding: 6px;">{t.col_changed.clone()}</th>
                                    <th></th>
                                </tr>
                            </thead>
                            <tbody>
                                <tr style="border-bottom: 1px solid var(--border, #30363d);">
                                    <td style="padding: 6px;">
                                        {l.dashboard.projects.demo.clone()}
                                        {is_demo.then(|| view! { <span class="project-current-badge">{format!(" · {}", t.current)}</span> })}
                                    </td>
                                    <td style="padding: 6px; color: var(--text-muted, #8b949e);">{l.dashboard.projects.demo_note.clone()}</td>
                                    <td></td>
                                    <td style="padding: 6px; white-space: nowrap;">
                                        <button class="project-btn" prop:disabled=is_demo
                                            on:click=move |_| { ctx.choose(DEMO_ID); close(); }>{t.open.clone()}</button>
                                    </td>
                                </tr>
                                {metas.is_empty().then(|| view! {
                                    <tr><td colspan="4" style="padding: 8px 6px; color: var(--text-muted, #8b949e);">{t.none.clone()}</td></tr>
                                })}
                                {metas.into_iter().map(|m| {
                                    let t = t.clone();
                                    let id = m.id.clone();
                                    let is_current = id == current;
                                    let contents = t.contents
                                        .replace("{l}", &m.luminaires.to_string())
                                        .replace("{s}", &m.sensors.to_string())
                                        .replace("{c}", &m.scenes.to_string())
                                        .replace("{f}", &m.floors.to_string());
                                    let (i1, i2, i3, i4, i5, i6, i7) = (id.clone(), id.clone(), id.clone(), id.clone(), id.clone(), id.clone(), id.clone());
                                    let (name, name2) = (m.name.clone(), m.name.clone());
                                    let note = t.share_unsupported.clone();
                                    view! {
                                        <tr class="projects-overview-row" data-id=id.clone() style="border-bottom: 1px solid var(--border, #30363d);">
                                            <td style="padding: 6px;">
                                                <input class="project-name" type="text" prop:value=m.name.clone()
                                                    style="min-width: 180px;"
                                                    on:change=move |ev| ctx.rename_project(&i1, &event_target_value(&ev)) />
                                                {is_current.then(|| view! { <span class="project-current-badge">{format!(" · {}", t.current)}</span> })}
                                            </td>
                                            <td style="padding: 6px;">{contents}</td>
                                            <td style="padding: 6px; white-space: nowrap;">{local_time(m.modified_at)}</td>
                                            <td style="padding: 6px; display: flex; gap: 4px; flex-wrap: wrap;">
                                                <button class="project-btn" prop:disabled=is_current
                                                    on:click=move |_| { ctx.choose(&i2); close(); }>{t.open.clone()}</button>
                                                <button class="project-btn project-edit" on:click={
                                                    let id = id.clone();
                                                    move |_| { ctx.notice.set(None); ctx.editing.set(Some(id.clone())); }
                                                }>{l.dashboard.project_editor.edit.clone()}</button>
                                                <button class="project-btn" on:click=move |_| ctx.duplicate_project(&i3)>{t.duplicate.clone()}</button>
                                                <button class="project-btn" on:click=move |_| ctx.export_project(&i4)>{t.export.clone()}</button>
                                                <button class="project-btn project-share-file" on:click=move |_| ctx.share_project_file(&i5, note.clone())>{t.share_file.clone()}</button>
                                                <button class="project-btn project-share-link" on:click=move |_| copy_link(i6.clone(), name.clone())>{t.share_link.clone()}</button>
                                                <button
                                                    class=move || if confirm.get().as_deref() == Some(i7.as_str()) { "project-btn danger" } else { "project-btn" }
                                                    on:click={
                                                        let id = id.clone();
                                                        move |_| {
                                                            if confirm.get_untracked().as_deref() == Some(id.as_str()) {
                                                                confirm.set(None);
                                                                ctx.delete_project(&id);
                                                            } else {
                                                                confirm.set(Some(id.clone()));
                                                            }
                                                        }
                                                    }
                                                >{
                                                    let id = id.clone();
                                                    let t = t.clone();
                                                    move || if confirm.get().as_deref() == Some(id.as_str()) {
                                                        t.confirm_delete.replace("{name}", &name2)
                                                    } else {
                                                        format!("🗑 {}", t.delete)
                                                    }
                                                }</button>
                                            </td>
                                        </tr>
                                    }
                                }).collect_view()}
                            </tbody>
                        </table>
                        </div>
                        <div style="display: flex; gap: 8px; margin-top: 12px; flex-wrap: wrap;">
                            <button class="project-btn" on:click=move |_| ctx.new_project()>{t.new.clone()}</button>
                            <label class="project-btn">
                                {t.import.clone()}
                                <input type="file" accept=".json" style="display:none" node_ref=import_ref on:change=on_import/>
                            </label>
                        </div>
            }
            .into_any()
        }}
                </div>
            </div>
        })}
    }
    .into_any()
}
