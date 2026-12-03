//! Projects: named sets of luminaires, sensors, Light scenes, documents and
//! floors, and their file format (`*.candelabra.json`) shared by the web app
//! and the native apps.
//!
//! The built-in **Demo** project ([`DEMO_ID`]) is not stored: an app shows
//! the bundled templates and the demo sensors for it, and it is read-only
//! (a file opened while it is shown starts a new project). Where user
//! projects are kept is the app's business (the web: IndexedDB; native:
//! files); they travel as a project file ([`export_json`] /
//! [`import_json`]) or a share link ([`share_payload`]). Each project
//! remembers the luminaire open in the editor ([`Project::active`], also in
//! the project file). The old "recently opened" library
//! ([`crate::library`]) is moved into a project once ([`from_library`]).

use serde::{Deserialize, Serialize};

use crate::library::{content_id, Library, LibrarySource};

/// Id of the built-in demo project.
pub const DEMO_ID: &str = "demo";
/// File name ending of exported projects.
pub const FILE_SUFFIX: &str = ".candelabra.json";
/// `format` value of a project file.
const FILE_FORMAT: &str = "candelabra-project";

/// Luminaire, sensor, Light scene or document.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    Luminaire,
    Sensor,
    /// A saved Light scene (`eulumdat_scene::doc::SceneDoc` as JSON).
    Scene,
    /// A datasheet PDF or a chart picture kept as source material (content:
    /// the file's bytes, base64): spectra (and later light distributions)
    /// are digitized from it and can be redone. Older app versions refuse a
    /// project file holding one, like scenes before.
    Document,
    /// A whole floor of the Interior designer (`eulumdat::zonal::FloorDesign`
    /// as JSON): its rooms, their designs and luminaires, the plan's
    /// document and placement. Older app versions refuse it, like scenes.
    Floor,
}

/// Largest document kept in a project (bytes): datasheets are a few MB.
pub const DOCUMENT_MAX_BYTES: usize = 40 << 20;

/// Item id of a saved Light scene: `scene-<doc id>`, so saving it again
/// replaces it (content ids change with every edit).
pub fn scene_item_id(content: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(content).ok()?;
    let id = v.get("id")?.as_str()?;
    Some(format!("scene-{id}"))
}

/// Item id of a floor: `floor-<floor id>` (saving it again replaces it).
pub fn floor_item_id(content: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(content).ok()?;
    let id = v.get("id")?.as_str()?;
    Some(format!("floor-{id}"))
}

/// One file of a project (raw text, re-parsed when used).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ProjectItem {
    /// Content hash (`library::content_id`): the same file twice is one
    /// item. A scene: `scene-<doc id>` ([`scene_item_id`]).
    pub id: String,
    /// File name as shown (a GLDF part keeps `x.gldf/ldc/y.ldt`).
    pub name: String,
    pub content: String,
    pub kind: ItemKind,
    pub source: LibrarySource,
    /// `Date.now()` (ms) when added or last opened.
    pub added_at: f64,
    /// A spectrum file attached to this luminaire (LDT and IES carry no
    /// spectrum; vendors offer it as a separate download). Applied every
    /// time the item is opened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spectrum: Option<AttachedSpectrum>,
    /// Linked with the same item (the same content) in other projects of
    /// the user's: its name and spectrum are kept the same in all of them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub linked: bool,
}

/// A spectrum file as attached to a project luminaire: its name and text.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AttachedSpectrum {
    pub name: String,
    pub text: String,
}

impl ProjectItem {
    pub fn new(
        name: &str,
        content: String,
        kind: ItemKind,
        source: LibrarySource,
        now: f64,
    ) -> Self {
        let id = match kind {
            ItemKind::Scene => scene_item_id(&content).unwrap_or_else(|| content_id(&content)),
            ItemKind::Floor => floor_item_id(&content).unwrap_or_else(|| content_id(&content)),
            _ => content_id(&content),
        };
        Self {
            id,
            name: name.to_string(),
            content,
            kind,
            source,
            added_at: now,
            spectrum: None,
            linked: false,
        }
    }

    /// A document item from a file's bytes (stored base64).
    pub fn document(name: &str, bytes: &[u8], now: f64) -> Self {
        use base64::Engine as _;
        let content = base64::engine::general_purpose::STANDARD.encode(bytes);
        Self::new(
            name,
            content,
            ItemKind::Document,
            LibrarySource::LocalFile,
            now,
        )
    }

    /// The bytes of a document item.
    pub fn document_bytes(&self) -> Option<Vec<u8>> {
        use base64::Engine as _;
        (self.kind == ItemKind::Document)
            .then(|| {
                base64::engine::general_purpose::STANDARD
                    .decode(&self.content)
                    .ok()
            })
            .flatten()
    }

    /// Size of a document in bytes (from its base64 length).
    pub fn document_size(&self) -> usize {
        self.content.len() / 4 * 3
    }

    /// A luminaire item that is only a spectrum (a .spd / .spdx / .csv file,
    /// a spectrum typed in or digitized from a chart).
    pub fn is_spectrum(&self) -> bool {
        let n = self.name.to_ascii_lowercase();
        self.kind == ItemKind::Luminaire
            && (n.ends_with(".spd")
                || n.ends_with(".spdx")
                || n.ends_with(".csv")
                || self.content.trim_start().starts_with("# custom spectrum"))
    }

    /// GLDF content type of a sensor item (SensXML is sniffed).
    pub fn sensor_content_type(&self) -> &'static str {
        if self.content.contains("<SensXML") {
            "sensor/sensxml"
        } else {
            "sensor/sensldt"
        }
    }
}

/// A named set of luminaires and sensors.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Project {
    pub id: String,
    pub name: String,
    /// Newest first.
    pub items: Vec<ProjectItem>,
    pub created_at: f64,
    pub modified_at: f64,
    /// Item id of the luminaire open in the editor (see
    /// [`Self::active_luminaire`]).
    #[serde(default)]
    pub active: Option<String>,
}

impl Project {
    /// The built-in demo project (its items are the bundled templates and
    /// the demo sensors, supplied by the UI, not stored here).
    pub fn demo(name: &str) -> Self {
        Self {
            id: DEMO_ID.to_string(),
            name: name.to_string(),
            items: Vec::new(),
            created_at: 0.0,
            modified_at: 0.0,
            active: None,
        }
    }

    /// An empty project with a fresh id (time + a per-session counter).
    pub fn new(name: &str, now: f64) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            id: format!(
                "p{:x}-{:x}",
                now as u64,
                NEXT.fetch_add(1, Ordering::Relaxed)
            ),
            name: name.to_string(),
            items: Vec::new(),
            created_at: now,
            modified_at: now,
            active: None,
        }
    }

    pub fn is_demo(&self) -> bool {
        self.id == DEMO_ID
    }

    pub fn luminaires(&self) -> impl Iterator<Item = &ProjectItem> {
        self.items.iter().filter(|i| i.kind == ItemKind::Luminaire)
    }

    pub fn sensors(&self) -> impl Iterator<Item = &ProjectItem> {
        self.items.iter().filter(|i| i.kind == ItemKind::Sensor)
    }

    pub fn scenes(&self) -> impl Iterator<Item = &ProjectItem> {
        self.items.iter().filter(|i| i.kind == ItemKind::Scene)
    }

    pub fn floors(&self) -> impl Iterator<Item = &ProjectItem> {
        self.items.iter().filter(|i| i.kind == ItemKind::Floor)
    }

    pub fn documents(&self) -> impl Iterator<Item = &ProjectItem> {
        self.items.iter().filter(|i| i.kind == ItemKind::Document)
    }

    /// Give item `id` a new name (the content and id stay). False when there
    /// is no such item or the name is empty.
    pub fn rename_item(&mut self, id: &str, name: &str) -> bool {
        let name = name.trim();
        match self.items.iter_mut().find(|i| i.id == id) {
            Some(item) if !name.is_empty() => {
                item.name = name.to_string();
                true
            }
            _ => false,
        }
    }

    /// Take the attached spectrum off luminaire `id`.
    pub fn detach_spectrum(&mut self, id: &str) -> bool {
        match self.items.iter_mut().find(|i| i.id == id) {
            Some(item) if item.spectrum.is_some() => {
                item.spectrum = None;
                true
            }
            _ => false,
        }
    }

    /// Add an item at the front; the same content moves to the front with
    /// the new name and time instead of being added twice.
    pub fn add(&mut self, mut item: ProjectItem) {
        // the same file again keeps the spectrum attached to it
        if item.spectrum.is_none() {
            item.spectrum = self
                .items
                .iter()
                .find(|i| i.id == item.id)
                .and_then(|i| i.spectrum.clone());
        }
        self.items.retain(|i| i.id != item.id);
        self.modified_at = self.modified_at.max(item.added_at);
        self.items.insert(0, item);
    }

    pub fn remove(&mut self, id: &str) {
        self.items.retain(|i| i.id != id);
        if self.active.as_deref() == Some(id) {
            self.active = None;
        }
    }

    /// Attach a spectrum file to the luminaire item `id` (replacing one
    /// attached before). False when there is no such luminaire.
    pub fn attach_spectrum(&mut self, id: &str, spectrum: AttachedSpectrum) -> bool {
        match self
            .items
            .iter_mut()
            .find(|i| i.id == id && i.kind == ItemKind::Luminaire)
        {
            Some(item) => {
                item.spectrum = Some(spectrum);
                true
            }
            None => false,
        }
    }

    /// The luminaire to show for this project: the one open last, else
    /// the newest.
    pub fn active_luminaire(&self) -> Option<&ProjectItem> {
        self.active
            .as_deref()
            .and_then(|id| {
                self.items
                    .iter()
                    .find(|i| i.id == id && i.kind == ItemKind::Luminaire)
            })
            .or_else(|| self.luminaires().next())
    }

    /// A copy under a new name and id.
    pub fn duplicate(&self, name: &str, now: f64) -> Self {
        let mut p = Self::new(name, now);
        p.items = self.items.clone();
        p.active = self.active.clone();
        p
    }
}

/// Short description for the project list.
#[derive(Clone, Debug, PartialEq)]
pub struct ProjectMeta {
    pub id: String,
    pub name: String,
    pub luminaires: usize,
    pub sensors: usize,
    pub scenes: usize,
    pub floors: usize,
    pub documents: usize,
    pub modified_at: f64,
}

impl From<&Project> for ProjectMeta {
    fn from(p: &Project) -> Self {
        Self {
            id: p.id.clone(),
            name: p.name.clone(),
            luminaires: p.luminaires().count(),
            sensors: p.sensors().count(),
            scenes: p.scenes().count(),
            floors: p.floors().count(),
            documents: p.documents().count(),
            modified_at: p.modified_at,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct FileItem {
    name: String,
    kind: ItemKind,
    content: String,
    #[serde(default = "local_file")]
    source: LibrarySource,
    /// A spectrum file attached to a luminaire (written only when there is one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    spectrum: Option<AttachedSpectrum>,
}

fn local_file() -> LibrarySource {
    LibrarySource::LocalFile
}

#[derive(Serialize, Deserialize)]
struct ProjectFile {
    format: String,
    version: u32,
    name: String,
    items: Vec<FileItem>,
    /// Index in `items` of the luminaire open when the file was saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    active: Option<usize>,
}

/// The project as a file (pretty JSON, the file contents inside).
pub fn export_json(p: &Project) -> String {
    export_json_with(p, true)
}

/// The project as a file, with or without its saved Light scenes (its
/// documents always).
pub fn export_json_with(p: &Project, scenes: bool) -> String {
    export_json_opts(p, scenes, true)
}

/// The project as a file, with or without its saved Light scenes and its
/// documents (datasheet PDFs, chart pictures: often the biggest part).
pub fn export_json_opts(p: &Project, scenes: bool, documents: bool) -> String {
    serde_json::to_string_pretty(&project_file(p, scenes, documents)).unwrap_or_default()
}

fn project_file(p: &Project, scenes: bool, documents: bool) -> ProjectFile {
    let items: Vec<&ProjectItem> = p
        .items
        .iter()
        .filter(|i| scenes || i.kind != ItemKind::Scene)
        .filter(|i| documents || i.kind != ItemKind::Document)
        .collect();
    ProjectFile {
        format: FILE_FORMAT.to_string(),
        version: 1,
        name: p.name.clone(),
        items: items
            .iter()
            .map(|i| FileItem {
                name: i.name.clone(),
                kind: i.kind,
                content: i.content.clone(),
                source: i.source.clone(),
                spectrum: i.spectrum.clone(),
            })
            .collect(),
        active: p
            .active
            .as_deref()
            .and_then(|id| items.iter().position(|i| i.id == id)),
    }
}

/// A project from a project file (new id; the order of the file is kept).
pub fn import_json(text: &str, now: f64) -> Result<Project, String> {
    let f: ProjectFile = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if f.format != FILE_FORMAT {
        return Err(format!("not a project file (format {:?})", f.format));
    }
    let mut p = Project::new(&f.name, now);
    let active = f
        .active
        .and_then(|k| f.items.get(k))
        .map(|it| content_id(&it.content));
    for (k, it) in f.items.into_iter().enumerate().rev() {
        let mut item = ProjectItem::new(&it.name, it.content, it.kind, it.source, now - k as f64);
        item.spectrum = it.spectrum;
        p.add(item);
    }
    p.active = active.filter(|id| p.items.iter().any(|i| &i.id == id));
    p.modified_at = now;
    Ok(p)
}

/// Link key of a shared project: `#project=<payload>`.
pub const SHARE_LINK_KEY: &str = "project";
/// Longest payload put into a link (characters); longer links are cut by
/// mail and chat programs, so those projects are shared as a file.
pub const SHARE_LINK_MAX_CHARS: usize = 32_000;
/// Largest project a link may unpack to (bytes).
const SHARE_UNPACKED_MAX: usize = 32 << 20;

/// The project packed for a link: the project file (compact JSON, with its
/// scenes and attached spectra, without its documents: too big for a link),
/// deflated, base64url. It goes after `#`, which browsers never send to a
/// server.
pub fn share_payload(p: &Project) -> String {
    use base64::Engine as _;
    let json = serde_json::to_string(&project_file(p, true, false)).unwrap_or_default();
    let packed = miniz_oxide::deflate::compress_to_vec(json.as_bytes(), 9);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(packed)
}

/// A project from a link payload ([`share_payload`]); a new project like an
/// opened project file.
pub fn from_share_payload(payload: &str, now: f64) -> Result<Project, String> {
    use base64::Engine as _;
    let packed = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload.trim().trim_end_matches('='))
        .map_err(|e| e.to_string())?;
    let json = miniz_oxide::inflate::decompress_to_vec_with_limit(&packed, SHARE_UNPACKED_MAX)
        .map_err(|e| format!("{e:?}"))?;
    import_json(&String::from_utf8(json).map_err(|e| e.to_string())?, now)
}

/// The old "recently opened" library as a project (luminaire files only;
/// the library never held sensors). `None` when it is empty.
pub fn from_library(lib: &Library, name: &str, now: f64) -> Option<Project> {
    if lib.entries.is_empty() {
        return None;
    }
    let mut p = Project::new(name, now);
    for e in lib.entries.iter().rev() {
        p.add(ProjectItem {
            id: e.id.clone(),
            name: e.name.clone(),
            content: e.content.clone(),
            kind: ItemKind::Luminaire,
            source: e.source.clone(),
            added_at: e.added_at,
            spectrum: None,
            linked: false,
        });
    }
    p.modified_at = now;
    Some(p)
}

/// A name not used yet: `base`, `base 2`, `base 3`, …
pub fn unique_name(base: &str, taken: &[String]) -> String {
    if !taken.iter().any(|t| t == base) {
        return base.to_string();
    }
    // "Name 2" counts on ("Name 3"), not "Name 2 2". Larger numbers (a
    // year) are part of the name.
    let (stem, first) = match base.rsplit_once(' ') {
        Some((stem, n)) if !stem.is_empty() => match n.parse::<u32>() {
            Ok(n) if (2..1000).contains(&n) => (stem, n + 1),
            _ => (base, 2),
        },
        _ => (base, 2),
    };
    (first..)
        .map(|n| format!("{stem} {n}"))
        .find(|c| !taken.iter().any(|t| t == c))
        .unwrap_or_else(|| base.to_string())
}

// ── Browser storage ─────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::LibraryEntry;

    fn item(name: &str, content: &str, kind: ItemKind, t: f64) -> ProjectItem {
        ProjectItem::new(name, content.into(), kind, LibrarySource::LocalFile, t)
    }

    /// A datasheet PDF kept as a document: bytes back unchanged, in the
    /// project file, never in a share link; renaming and spectra.
    #[test]
    fn documents_spectra_and_renaming() {
        let mut p = Project::new("Datasheets", 1.0);
        let pdf: Vec<u8> = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3 binary \x00\x01\xff"
            .iter()
            .copied()
            .cycle()
            .take(5000)
            .collect();
        let doc = ProjectItem::document("XE-G datasheet.pdf", &pdf, 2.0);
        let doc_id = doc.id.clone();
        assert_eq!(doc.kind, ItemKind::Document);
        assert_eq!(doc.document_bytes().unwrap(), pdf);
        assert!((doc.document_size() as i64 - pdf.len() as i64).abs() <= 3);
        p.add(doc);
        p.add(item("lamp.ldt", "LDT text", ItemKind::Luminaire, 3.0));
        p.add(item(
            "amber.spd",
            "380 0\n590 1\n780 0\n",
            ItemKind::Luminaire,
            4.0,
        ));
        let lamp = p
            .items
            .iter()
            .find(|i| i.name == "lamp.ldt")
            .unwrap()
            .id
            .clone();
        assert!(!p.items.iter().find(|i| i.id == lamp).unwrap().is_spectrum());
        assert!(p
            .items
            .iter()
            .find(|i| i.name == "amber.spd")
            .unwrap()
            .is_spectrum());
        assert_eq!(p.documents().count(), 1);
        assert_eq!(ProjectMeta::from(&p).documents, 1);
        // rename keeps the id; empty names are refused
        assert!(p.rename_item(&lamp, "  Downlight 3000 K  "));
        assert!(!p.rename_item(&lamp, "   "));
        assert_eq!(
            p.items.iter().find(|i| i.id == lamp).unwrap().name,
            "Downlight 3000 K"
        );
        // a spectrum on and off
        assert!(p.attach_spectrum(
            &lamp,
            AttachedSpectrum {
                name: "a.spd".into(),
                text: "x".into()
            }
        ));
        assert!(p.detach_spectrum(&lamp));
        assert!(!p.detach_spectrum(&lamp));
        // project file: the document travels; the link leaves it out
        let file = export_json(&p);
        let back = import_json(&file, 9.0).unwrap();
        let d = back
            .documents()
            .next()
            .expect("document in the project file");
        assert_eq!(d.id, doc_id);
        assert_eq!(d.document_bytes().unwrap(), pdf);
        let lean = import_json(&export_json_opts(&p, true, false), 9.0).unwrap();
        assert_eq!(lean.documents().count(), 0);
        let linked = from_share_payload(&share_payload(&p), 9.0).unwrap();
        assert_eq!(linked.documents().count(), 0);
        assert_eq!(linked.luminaires().count(), 2);
    }

    #[test]
    fn a_project_travels_in_a_link() {
        let mut p = Project::new("Shop window", 1.0);
        let ldt = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/templates/fluorescent_luminaire.ldt"
        ))
        .unwrap_or_else(|_| "LDT ".repeat(2000));
        p.add(item("lamp.ldt", &ldt, ItemKind::Luminaire, 2.0));
        p.add(item(
            "other.spd",
            "380 0\n500 1\n780 0\n",
            ItemKind::Luminaire,
            3.0,
        ));
        let id = p.items[1].id.clone();
        let spd = AttachedSpectrum {
            name: "lamp.spd".into(),
            text: "380 0\n590 1\n780 0\n".into(),
        };
        assert!(p.attach_spectrum(&id, spd.clone()));
        p.active = Some(id.clone());

        let payload = share_payload(&p);
        assert!(payload.len() < SHARE_LINK_MAX_CHARS, "{}", payload.len());
        assert!(payload
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
        let back = from_share_payload(&payload, 9.0).unwrap();
        assert_ne!(back.id, p.id, "a link opens a copy");
        assert_eq!(back.name, p.name);
        assert_eq!(back.items.len(), 2);
        let lamp = back.items.iter().find(|i| i.name == "lamp.ldt").unwrap();
        assert_eq!(lamp.content, ldt);
        assert_eq!(lamp.spectrum.as_ref(), Some(&spd));
        assert_eq!(back.active.as_deref(), Some(lamp.id.as_str()));
        // the project file carries the attached spectrum too
        let file = import_json(&export_json(&p), 5.0).unwrap();
        assert_eq!(
            file.items
                .iter()
                .find(|i| i.name == "lamp.ldt")
                .unwrap()
                .spectrum,
            Some(spd)
        );
        // a damaged link is an error, not a panic
        assert!(from_share_payload("not-a-project", 1.0).is_err());
        assert!(from_share_payload(&payload[..payload.len() / 2], 1.0).is_err());
    }

    #[test]
    fn an_attached_spectrum_stays_with_its_luminaire() {
        let mut p = Project::new("x", 1.0);
        p.add(item("lamp.ldt", "LDT", ItemKind::Luminaire, 2.0));
        let id = p.items[0].id.clone();
        let spd = AttachedSpectrum {
            name: "lamp.spd".into(),
            text: "380 0\n500 1\n780 0\n".into(),
        };
        assert!(p.attach_spectrum(&id, spd.clone()));
        assert!(!p.attach_spectrum("nope", spd.clone()));
        // opening the same file again keeps it
        p.add(item("lamp-again.ldt", "LDT", ItemKind::Luminaire, 3.0));
        assert_eq!(p.items[0].spectrum.as_ref(), Some(&spd));
        // and it travels in the project file
        let json = serde_json::to_string(&p).unwrap();
        let back: Project = serde_json::from_str(&json).unwrap();
        assert_eq!(back.items[0].spectrum.as_ref(), Some(&spd));
        // items without one stay as they were written
        let plain = serde_json::to_string(&item("b.ldt", "B", ItemKind::Luminaire, 1.0)).unwrap();
        assert!(!plain.contains("spectrum"));
    }

    #[test]
    fn add_dedups_by_content_and_refronts() {
        let mut p = Project::new("x", 1.0);
        p.add(item("a.ldt", "AAA", ItemKind::Luminaire, 2.0));
        p.add(item("s.ldt", "SSS", ItemKind::Sensor, 3.0));
        p.add(item("a-again.ldt", "AAA", ItemKind::Luminaire, 4.0));
        assert_eq!(p.items.len(), 2);
        assert_eq!(p.items[0].name, "a-again.ldt");
        assert_eq!(p.luminaires().count(), 1);
        assert_eq!(p.sensors().count(), 1);
        assert_eq!(p.modified_at, 4.0);
        p.remove(&p.items[0].id.clone());
        assert_eq!(p.items.len(), 1);
    }

    #[test]
    fn export_import_round_trip() {
        let mut p = Project::new("Project X", 10.0);
        p.add(item("lum.ldt", "LUM", ItemKind::Luminaire, 11.0));
        p.add(item("pir.xml", "<SensXML/>", ItemKind::Sensor, 12.0));
        let json = export_json(&p);
        assert!(json.contains("candelabra-project"));
        let q = import_json(&json, 20.0).unwrap();
        assert_ne!(q.id, p.id);
        assert_eq!(q.name, "Project X");
        let names: Vec<_> = q.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["pir.xml", "lum.ldt"]);
        assert_eq!(q.items[0].kind, ItemKind::Sensor);
        assert_eq!(q.items[0].sensor_content_type(), "sensor/sensxml");
        assert!(import_json(
            "{\"format\":\"other\",\"version\":1,\"name\":\"\",\"items\":[]}",
            0.0
        )
        .is_err());
        assert!(import_json("not json", 0.0).is_err());
    }

    #[test]
    fn active_luminaire_is_remembered_and_travels_in_the_file() {
        let mut p = Project::new("Project X", 10.0);
        assert!(p.active_luminaire().is_none());
        p.add(item("a.ldt", "AAA", ItemKind::Luminaire, 11.0));
        p.add(item("b.ldt", "BBB", ItemKind::Luminaire, 12.0));
        p.add(item("s.xml", "<SensXML/>", ItemKind::Sensor, 13.0));
        // nothing chosen: the newest luminaire
        assert_eq!(p.active_luminaire().unwrap().name, "b.ldt");
        let a = p
            .items
            .iter()
            .find(|i| i.name == "a.ldt")
            .unwrap()
            .id
            .clone();
        p.active = Some(a.clone());
        assert_eq!(p.active_luminaire().unwrap().name, "a.ldt");
        // a sensor id is not a luminaire
        let s = p.items[0].id.clone();
        p.active = Some(s);
        assert_eq!(p.active_luminaire().unwrap().name, "b.ldt");
        p.active = Some(a.clone());

        let json = export_json(&p);
        assert!(json.contains("\"active\": 2"), "{json}");
        let q = import_json(&json, 20.0).unwrap();
        assert_eq!(q.active.as_deref(), Some(a.as_str()));
        assert_eq!(q.active_luminaire().unwrap().name, "a.ldt");
        assert_eq!(p.duplicate("copy", 30.0).active, p.active);

        // older files without the field still open
        let old = json.replace(",\n  \"active\": 2", "");
        assert!(!old.contains("active"));
        assert_eq!(import_json(&old, 21.0).unwrap().active, None);

        // removing the open luminaire falls back to the newest
        p.remove(&a);
        assert_eq!(p.active, None);
        assert_eq!(p.active_luminaire().unwrap().name, "b.ldt");
    }

    #[test]
    fn stored_projects_without_active_still_load() {
        let p = Project::new("x", 1.0);
        let mut v: serde_json::Value = serde_json::to_value(&p).unwrap();
        v.as_object_mut().unwrap().remove("active");
        let q: Project = serde_json::from_value(v).unwrap();
        assert_eq!(q.active, None);
    }

    #[test]
    fn library_becomes_a_project() {
        assert!(from_library(&Library::default(), "My files", 1.0).is_none());
        let mut lib = Library::default();
        for (i, n) in ["old.ldt", "new.ldt"].iter().enumerate() {
            lib.push(LibraryEntry {
                id: content_id(n),
                name: n.to_string(),
                content: n.to_string(),
                source: LibrarySource::LocalFile,
                added_at: i as f64,
            });
        }
        let p = from_library(&lib, "My files", 5.0).unwrap();
        let names: Vec<_> = p.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["new.ldt", "old.ldt"]);
        assert!(p.items.iter().all(|i| i.kind == ItemKind::Luminaire));
    }

    #[test]
    fn unique_names() {
        let taken = vec![
            "Untitled project".to_string(),
            "Untitled project 2".to_string(),
        ];
        assert_eq!(
            unique_name("Untitled project", &taken),
            "Untitled project 3"
        );
        assert_eq!(unique_name("Other", &taken), "Other");
        // a numbered name counts on
        assert_eq!(
            unique_name("Untitled project 2", &taken),
            "Untitled project 3"
        );
        let years = vec!["Lab 2026".to_string()];
        assert_eq!(unique_name("Lab 2026", &years), "Lab 2026 2");
    }

    #[test]
    fn demo_is_special() {
        assert!(Project::demo("Demo").is_demo());
        assert!(!Project::new("x", 1.0).is_demo());
        assert_ne!(Project::new("a", 1.0).id, DEMO_ID);
    }

    #[test]
    fn scenes_keep_their_id_and_travel_in_the_file() {
        let mut p = Project::new("x", 1.0);
        let doc = |name: &str, x: f32| {
            format!(
                r#"{{"id":"s1","name":"{name}","settings":{{"scene":"street"}},"moves":[["Person",[{x},1.0]]]}}"#
            )
        };
        p.add(item("Street", &doc("Street", 1.0), ItemKind::Scene, 2.0));
        assert_eq!(p.items[0].id, "scene-s1");
        // saved again after an edit: the same item, new content
        p.add(item(
            "Street 2",
            &doc("Street 2", 3.0),
            ItemKind::Scene,
            3.0,
        ));
        assert_eq!(p.scenes().count(), 1);
        assert_eq!(p.items[0].name, "Street 2");
        assert!(p.items[0].content.contains("3"));
        assert_eq!(p.luminaires().count(), 0);
        let q = import_json(&export_json(&p), 9.0).unwrap();
        assert_eq!(q.scenes().count(), 1);
        assert_eq!(q.items[0].id, "scene-s1");
        assert_eq!(q.items[0].kind, ItemKind::Scene);
    }

    #[test]
    fn a_project_file_can_leave_the_scenes_out() {
        let mut p = Project::new("x", 1.0);
        p.add(item("a.ldt", "LDT A", ItemKind::Luminaire, 1.0));
        p.add(item(
            "Street",
            r#"{"id":"s1","name":"Street"}"#,
            ItemKind::Scene,
            2.0,
        ));
        p.add(item("b.ldt", "LDT B", ItemKind::Luminaire, 3.0));
        // the open luminaire sits behind the scene in the list
        p.active = Some(p.luminaires().last().unwrap().id.clone());
        let active_name = p.active_luminaire().unwrap().name.clone();
        let q = import_json(&export_json_with(&p, false), 9.0).unwrap();
        assert_eq!(q.scenes().count(), 0);
        assert_eq!(q.luminaires().count(), 2);
        assert_eq!(q.active_luminaire().unwrap().name, active_name);
        let r = import_json(&export_json_with(&p, true), 9.0).unwrap();
        assert_eq!(r.scenes().count(), 1);
    }
}
