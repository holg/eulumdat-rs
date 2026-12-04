//! The projects of an app: the user's projects, the one in use, and where
//! they are kept. The native apps keep them as files in a folder of theirs
//! ([`Folder`]); the web still keeps its own in IndexedDB until its shell
//! moves onto shared code.
//!
//! The built-in Demo project ([`DEMO_ID`]) is the app's samples and the
//! demo sensors and is never stored: a file opened while it is in use
//! starts a new project ("Untitled project"), as on the web. Every change
//! of a project is written at once.

use std::sync::Arc;

use crate::app::Luminaire;
use crate::library::LibrarySource;
use crate::project::{
    export_json, import_json, AttachedSpectrum, ItemKind, Project, ProjectItem, ProjectMeta,
    DEMO_ID,
};

/// Where an app keeps its projects.
pub trait Storage: Send + Sync {
    /// Every project kept.
    fn load(&self) -> Vec<Project>;
    fn save(&self, project: &Project) -> Result<(), String>;
    fn delete(&self, id: &str) -> Result<(), String>;
    /// The project in use when the app last ran.
    fn current(&self) -> Option<String>;
    fn set_current(&self, id: &str);
}

/// Projects as files in a folder: `<id>.json` each, and `current` (the id
/// of the one in use).
#[cfg(not(target_arch = "wasm32"))]
pub struct Folder {
    pub dir: std::path::PathBuf,
}

#[cfg(not(target_arch = "wasm32"))]
impl Folder {
    pub fn new(dir: impl Into<std::path::PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    fn file(&self, id: &str) -> Option<std::path::PathBuf> {
        // (an id is ours: letters, digits and '-'; nothing that leaves the folder)
        let plain = !id.is_empty()
            && id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        plain.then(|| self.dir.join(format!("{id}.json")))
    }

    fn write(path: &std::path::Path, text: &str) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        // written whole or not at all
        let part = path.with_extension("json.part");
        std::fs::write(&part, text).map_err(|e| format!("{}: {e}", part.display()))?;
        std::fs::rename(&part, path).map_err(|e| format!("{}: {e}", path.display()))
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Storage for Folder {
    fn load(&self) -> Vec<Project> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut list: Vec<Project> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
            .filter_map(|p| std::fs::read_to_string(p).ok())
            .filter_map(|text| serde_json::from_str::<Project>(&text).ok())
            .filter(|p| !p.is_demo())
            .collect();
        list.sort_by(|a, b| b.modified_at.total_cmp(&a.modified_at));
        list
    }

    fn save(&self, project: &Project) -> Result<(), String> {
        let path = self
            .file(&project.id)
            .ok_or_else(|| format!("not a project id: {}", project.id))?;
        let text = serde_json::to_string(project).map_err(|e| e.to_string())?;
        Self::write(&path, &text)
    }

    fn delete(&self, id: &str) -> Result<(), String> {
        let path = self
            .file(id)
            .ok_or_else(|| format!("not a project id: {id}"))?;
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    fn current(&self) -> Option<String> {
        std::fs::read_to_string(self.dir.join("current"))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    fn set_current(&self, id: &str) {
        let _ = Self::write(&self.dir.join("current"), id);
    }
}

/// The time now (ms since 1970), what projects are dated with; the web has
/// no shared clock here (its projects are still its own).
pub fn now() -> f64 {
    if let Some(clock) = CLOCK.get() {
        return clock();
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64() * 1000.0)
    }
    #[cfg(target_arch = "wasm32")]
    {
        0.0
    }
}

/// The shell's clock (ms since 1970). Rust's own clock panics in a browser:
/// the web sets `js_sys::Date::now` here once; elsewhere the system's is
/// used.
static CLOCK: std::sync::OnceLock<fn() -> f64> = std::sync::OnceLock::new();

/// Use the shell's clock for every time a project is stamped with.
pub fn set_clock(clock: fn() -> f64) {
    let _ = CLOCK.set(clock);
}

/// What is in a project file of the user's: a luminaire, a sensor, a
/// spectrum (to attach), a document (a datasheet, a chart picture).
pub fn kind_of(name: &str, bytes: &[u8]) -> Option<ItemKind> {
    let lower = name.to_ascii_lowercase();
    let ending = lower.rsplit_once('.').map_or("", |(_, e)| e);
    match ending {
        "pdf" | "png" | "jpg" | "jpeg" | "webp" => Some(ItemKind::Document),
        "ldt" => {
            let text = crate::app::text_of(bytes);
            let sensor =
                eulumdat::Eulumdat::parse(&text).is_ok_and(|l| eulumdat::sensor::is_sensor_ldt(&l));
            Some(if sensor {
                ItemKind::Sensor
            } else {
                ItemKind::Luminaire
            })
        }
        "ies" | "json" => Some(ItemKind::Luminaire),
        "xml" => Some(if bytes.windows(8).take(800).any(|w| w == b"<SensXML") {
            ItemKind::Sensor
        } else {
            ItemKind::Luminaire
        }),
        _ => None,
    }
}

/// A spectrum file (attached to a luminaire, not an item of its own).
pub fn is_spectrum(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [".spd", ".spdx", ".csv"].iter().any(|e| lower.ends_with(e))
}

/// A project file (`*.candelabra.json`, or any JSON written as one).
pub fn is_project_file(name: &str, text: &str) -> bool {
    name.to_ascii_lowercase()
        .ends_with(crate::project::FILE_SUFFIX)
        || (name.to_ascii_lowercase().ends_with(".json") && text.contains("\"candelabra-project\""))
}

/// The ending of a luminaire file by its content (an item renamed by the
/// user keeps no ending): IES LM-63, an XML or JSON document, else EULUMDAT.
pub fn sniff_ending(text: &str) -> &'static str {
    let start = text.trim_start_matches('\u{feff}').trim_start();
    if start.starts_with("IESNA") || start.starts_with("IES:") {
        "ies"
    } else if start.starts_with('<') {
        "xml"
    } else if start.starts_with('{') {
        "json"
    } else {
        "ldt"
    }
}

/// A project luminaire as the one in work (its attached spectrum on it),
/// named as the item is.
pub fn luminaire_of(item: &ProjectItem) -> Result<Luminaire, String> {
    if item.kind != ItemKind::Luminaire {
        return Err(format!("{}: not a luminaire", item.name));
    }
    let known = item.name.rsplit_once('.').is_some_and(|(_, e)| {
        ["ldt", "ies", "xml", "json"].contains(&e.to_ascii_lowercase().as_str())
    });
    let file = if known {
        item.name.clone()
    } else {
        format!("{}.{}", item.name, sniff_ending(&item.content))
    };
    let mut l = Luminaire::from_file(&file, item.content.as_bytes())?;
    l.name = item.name.clone();
    if let Some(s) = &item.spectrum {
        let spectrum = crate::spectral::spectrum_from_file(&s.name, &s.text)?;
        let mut doc = (*l.doc).clone();
        eulumdat::atla::spd_loader::attach_spd(&mut doc, &spectrum, None);
        l.doc = Arc::new(doc);
    }
    Ok(l)
}

/// The user's projects and the one in use.
#[derive(Clone, Default)]
pub struct Projects {
    list: Vec<Project>,
    /// The id of the project in use; empty or [`DEMO_ID`]: the Demo.
    current: String,
    storage: Option<Arc<dyn Storage>>,
    /// What a project started by opening a file is called (the user's
    /// language; the shell says it).
    pub untitled: String,
    /// The last thing that could not be written (a full disk).
    pub error: Option<String>,
    /// Counts the changes (a shell that mirrors the projects compares it).
    rev: u64,
}

impl Projects {
    /// The projects kept in `storage`, the one in use as it was.
    pub fn kept_in(storage: Arc<dyn Storage>) -> Self {
        let list = storage.load();
        let current = storage
            .current()
            .filter(|id| list.iter().any(|p| &p.id == id))
            .unwrap_or_default();
        Self {
            list,
            current,
            storage: Some(storage),
            untitled: "Untitled project".to_string(),
            error: None,
            rev: 0,
        }
    }

    /// Counts every change of the projects or of the one in use.
    pub fn rev(&self) -> u64 {
        self.rev
    }

    /// Change a project of the user's with `f` and write it; `touch`:
    /// count it as a change (its time now, the top of the list). False
    /// when there is no such project (the Demo).
    pub fn edit(&mut self, id: &str, touch: bool, f: impl FnOnce(&mut Project)) -> bool {
        let Some(p) = self.list.iter_mut().find(|p| p.id == id) else {
            return false;
        };
        f(p);
        if touch {
            self.touched(id);
        } else {
            self.keep(id);
        }
        true
    }

    /// A project made elsewhere (a copy, one shared by a link, a project
    /// file the shell read) becomes one of the user's, the one in use. Its
    /// id.
    pub fn start(&mut self, p: Project) -> String {
        let id = p.id.clone();
        self.list.retain(|q| q.id != id);
        self.list.insert(0, p);
        self.keep(&id);
        self.set_current(&id);
        id
    }

    /// The user's projects, the newest change first.
    pub fn list(&self) -> &[Project] {
        &self.list
    }

    pub fn metas(&self) -> Vec<ProjectMeta> {
        self.list.iter().map(ProjectMeta::from).collect()
    }

    pub fn get(&self, id: &str) -> Option<&Project> {
        self.list.iter().find(|p| p.id == id)
    }

    /// The project in use (`None`: the Demo).
    pub fn current(&self) -> Option<&Project> {
        self.get(&self.current)
    }

    /// The id of the project in use ([`DEMO_ID`] for the Demo).
    pub fn current_id(&self) -> &str {
        if self.current().is_some() {
            &self.current
        } else {
            DEMO_ID
        }
    }

    pub fn is_demo(&self) -> bool {
        self.current().is_none()
    }

    /// Write a project (and say so when that fails).
    fn keep(&mut self, id: &str) {
        self.rev += 1;
        let Some(storage) = self.storage.clone() else {
            return;
        };
        if let Some(p) = self.get(id) {
            self.error = storage.save(p).err();
        }
    }

    /// A project was changed now: it goes to the top and is written.
    fn touched(&mut self, id: &str) {
        if let Some(i) = self.list.iter().position(|p| p.id == id) {
            let mut p = self.list.remove(i);
            p.modified_at = now().max(p.modified_at);
            self.list.insert(0, p);
        }
        self.keep(id);
    }

    fn set_current(&mut self, id: &str) {
        self.rev += 1;
        self.current = id.to_string();
        if let Some(storage) = &self.storage {
            storage.set_current(if id.is_empty() { DEMO_ID } else { id });
        }
    }

    /// A new empty project, the one in use. Its id.
    pub fn create(&mut self, name: &str) -> String {
        let name = name.trim();
        let name = if name.is_empty() {
            self.untitled.clone()
        } else {
            name.to_string()
        };
        let p = Project::new(&name, now());
        let id = p.id.clone();
        self.list.insert(0, p);
        self.keep(&id);
        self.set_current(&id);
        id
    }

    /// The project things made here go to: the one in use, a new one in
    /// the Demo. Its id.
    pub fn ensure(&mut self) -> String {
        if self.is_demo() {
            let untitled = self.untitled.clone();
            self.create(&untitled);
        }
        self.current.clone()
    }

    /// Keep an item in the project in use (a new project in the Demo)
    /// without making it the luminaire in work: a floor, its plan's file,
    /// the photometries of a building model. The item's id.
    pub fn put(&mut self, item: ProjectItem) -> String {
        let project = self.ensure();
        let id = item.id.clone();
        self.add_to(&project, item);
        id
    }

    /// Use another project ([`DEMO_ID`]: the Demo). False when there is no
    /// such project.
    pub fn choose(&mut self, id: &str) -> bool {
        if id == DEMO_ID || id.is_empty() {
            self.set_current("");
            return true;
        }
        if self.get(id).is_none() {
            return false;
        }
        self.set_current(id);
        true
    }

    pub fn rename(&mut self, id: &str, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() {
            return false;
        }
        let Some(p) = self.list.iter_mut().find(|p| p.id == id) else {
            return false;
        };
        if p.name == name {
            return false;
        }
        p.name = name.to_string();
        self.touched(id);
        true
    }

    /// A copy of a project under `name`, the one in use. Its id.
    pub fn duplicate(&mut self, id: &str, name: &str) -> Option<String> {
        let copy = self.get(id)?.duplicate(name, now());
        let new = copy.id.clone();
        self.list.insert(0, copy);
        self.keep(&new);
        self.set_current(&new);
        Some(new)
    }

    /// Delete a project (the Demo is in use then, when it was).
    pub fn delete(&mut self, id: &str) -> bool {
        let Some(i) = self.list.iter().position(|p| p.id == id) else {
            return false;
        };
        self.list.remove(i);
        self.rev += 1;
        if let Some(storage) = &self.storage {
            self.error = storage.delete(id).err();
        }
        if self.current == id {
            self.set_current("");
        }
        true
    }

    /// Add an item to the project in use; in the Demo a new project starts
    /// for it. The project's id.
    pub fn add(&mut self, item: ProjectItem) -> String {
        if self.is_demo() {
            let untitled = self.untitled.clone();
            self.create(&untitled);
        }
        let id = self.current.clone();
        let luminaire = (item.kind == ItemKind::Luminaire).then(|| item.id.clone());
        if let Some(p) = self.list.iter_mut().find(|p| p.id == id) {
            p.add(item);
            if let Some(item) = luminaire {
                p.active = Some(item);
            }
        }
        self.touched(&id);
        id
    }

    /// Add an item to a project of the user's (the project editor).
    pub fn add_to(&mut self, project: &str, item: ProjectItem) -> bool {
        let Some(p) = self.list.iter_mut().find(|p| p.id == project) else {
            return false;
        };
        p.add(item);
        self.touched(project);
        true
    }

    pub fn remove_item(&mut self, project: &str, item: &str) -> bool {
        let Some(p) = self.list.iter_mut().find(|p| p.id == project) else {
            return false;
        };
        let before = p.items.len();
        p.remove(item);
        let removed = p.items.len() < before;
        if removed {
            self.touched(project);
        }
        removed
    }

    pub fn rename_item(&mut self, project: &str, item: &str, name: &str) -> bool {
        let renamed = self
            .list
            .iter_mut()
            .find(|p| p.id == project)
            .is_some_and(|p| p.rename_item(item, name));
        if renamed {
            self.touched(project);
            for other in self.links_of(project, item) {
                let done = self
                    .list
                    .iter_mut()
                    .find(|p| p.id == other)
                    .is_some_and(|p| p.rename_item(item, name));
                if done {
                    self.keep(&other);
                }
            }
        }
        renamed
    }

    /// The other projects in which item `item` of `project` is linked (its
    /// ids; none when it is not linked there).
    fn links_of(&self, project: &str, item: &str) -> Vec<String> {
        let linked = self
            .get(project)
            .and_then(|p| p.items.iter().find(|i| i.id == item))
            .is_some_and(|i| i.linked);
        if !linked {
            return Vec::new();
        }
        self.list
            .iter()
            .filter(|p| p.id != project && p.items.iter().any(|i| i.id == item && i.linked))
            .map(|p| p.id.clone())
            .collect()
    }

    /// The names of the other projects item `item` of `project` is linked in.
    pub fn linked_in(&self, project: &str, item: &str) -> Vec<String> {
        self.links_of(project, item)
            .iter()
            .filter_map(|id| self.get(id).map(|p| p.name.clone()))
            .collect()
    }

    /// Item `item` of project `from` into project `to` (empty: a new
    /// project, the one in use stays): a copy, its own from then on, or
    /// linked (`link`): its name and attached spectrum stay the same in
    /// every project it is linked in. The project it went to; `None` when
    /// there is no such item, or `to` is `from` or the Demo.
    pub fn share_item(&mut self, from: &str, item: &str, to: &str, link: bool) -> Option<String> {
        let mut shared = self.get(from)?.items.iter().find(|i| i.id == item)?.clone();
        if to == from || to == DEMO_ID {
            return None;
        }
        let to = if to.is_empty() {
            let untitled = self.untitled.clone();
            self.create_beside(&untitled)
        } else {
            self.get(to)?;
            to.to_string()
        };
        shared.linked = link;
        shared.added_at = now();
        if link {
            if let Some(i) = self
                .list
                .iter_mut()
                .find(|p| p.id == from)
                .and_then(|p| p.items.iter_mut().find(|i| i.id == item))
            {
                i.linked = true;
            }
            self.keep(from);
        }
        self.add_to(&to, shared);
        Some(to)
    }

    /// A new empty project beside the one in use (which stays). Its id.
    fn create_beside(&mut self, name: &str) -> String {
        let p = Project::new(name, now());
        let id = p.id.clone();
        self.list.insert(0, p);
        self.keep(&id);
        id
    }

    pub fn attach_spectrum(&mut self, project: &str, item: &str, name: &str, text: &str) -> bool {
        let attached = self
            .list
            .iter_mut()
            .find(|p| p.id == project)
            .is_some_and(|p| {
                p.attach_spectrum(
                    item,
                    AttachedSpectrum {
                        name: name.to_string(),
                        text: text.to_string(),
                    },
                )
            });
        if attached {
            self.touched(project);
            let spectrum = AttachedSpectrum {
                name: name.to_string(),
                text: text.to_string(),
            };
            for other in self.links_of(project, item) {
                let done = self
                    .list
                    .iter_mut()
                    .find(|p| p.id == other)
                    .is_some_and(|p| p.attach_spectrum(item, spectrum.clone()));
                if done {
                    self.keep(&other);
                }
            }
        }
        attached
    }

    pub fn detach_spectrum(&mut self, project: &str, item: &str) -> bool {
        let detached = self
            .list
            .iter_mut()
            .find(|p| p.id == project)
            .is_some_and(|p| p.detach_spectrum(item));
        if detached {
            self.touched(project);
            for other in self.links_of(project, item) {
                let done = self
                    .list
                    .iter_mut()
                    .find(|p| p.id == other)
                    .is_some_and(|p| p.detach_spectrum(item));
                if done {
                    self.keep(&other);
                }
            }
        }
        detached
    }

    /// The luminaire open in the editor of a project (kept with it).
    pub fn set_active(&mut self, project: &str, item: &str) {
        let changed = match self.list.iter_mut().find(|p| p.id == project) {
            Some(p) if p.active.as_deref() != Some(item) => {
                p.active = Some(item.to_string());
                true
            }
            _ => false,
        };
        if changed {
            self.keep(project);
        }
    }

    /// A project file becomes a project of the user's, the one in use. Its
    /// id; the error says why not.
    pub fn import(&mut self, text: &str) -> Result<String, String> {
        let p = import_json(text, now())?;
        let id = p.id.clone();
        self.list.insert(0, p);
        self.keep(&id);
        self.set_current(&id);
        Ok(id)
    }

    /// A project as a file (`None` for the Demo or no such project).
    pub fn export(&self, id: &str) -> Option<String> {
        self.get(id).map(export_json)
    }
}

/// An item made from a file the user gave.
pub fn item_of(name: &str, bytes: &[u8], kind: ItemKind) -> ProjectItem {
    match kind {
        ItemKind::Document => ProjectItem::document(name, bytes, now()),
        _ => ProjectItem::new(
            name,
            crate::app::text_of(bytes),
            kind,
            LibrarySource::LocalFile,
            now(),
        ),
    }
}

#[cfg(test)]
mod tests;
