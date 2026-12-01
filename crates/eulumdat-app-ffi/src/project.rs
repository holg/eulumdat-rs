//! Projects through the shared app core ([`eulumdat_app::project`]): the
//! same `*.candelabra.json` files and share links as the web app.

use std::sync::{Arc, Mutex};

use eulumdat_app::project::{self, Project};

use crate::CandelabraError;

/// What a project holds, for lists.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ProjectSummary {
    pub id: String,
    pub name: String,
    pub luminaires: u32,
    pub sensors: u32,
    pub scenes: u32,
    pub floors: u32,
    pub documents: u32,
}

/// One project, held in Rust.
#[derive(uniffi::Object)]
pub struct ProjectHandle {
    inner: Mutex<Project>,
}

#[uniffi::export]
impl ProjectHandle {
    /// A new empty project (`now`: ms since 1970, the id's clock).
    #[uniffi::constructor]
    pub fn new(name: String, now: f64) -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(Project::new(&name, now)),
        })
    }

    /// A project file (`*.candelabra.json`).
    #[uniffi::constructor]
    pub fn from_json(text: String, now: f64) -> Result<Arc<Self>, CandelabraError> {
        let p = project::import_json(&text, now)
            .map_err(|message| CandelabraError::Parse { message })?;
        Ok(Arc::new(Self {
            inner: Mutex::new(p),
        }))
    }

    /// A share link's payload (`#project=…`).
    #[uniffi::constructor]
    pub fn from_share_payload(payload: String, now: f64) -> Result<Arc<Self>, CandelabraError> {
        let p = project::from_share_payload(&payload, now)
            .map_err(|message| CandelabraError::Parse { message })?;
        Ok(Arc::new(Self {
            inner: Mutex::new(p),
        }))
    }

    pub fn summary(&self) -> ProjectSummary {
        let p = self.inner.lock().unwrap();
        let m = project::ProjectMeta::from(&*p);
        ProjectSummary {
            id: m.id,
            name: m.name,
            luminaires: m.luminaires as u32,
            sensors: m.sensors as u32,
            scenes: m.scenes as u32,
            floors: m.floors as u32,
            documents: m.documents as u32,
        }
    }

    /// The project file's text.
    pub fn to_json(&self) -> String {
        project::export_json(&self.inner.lock().unwrap())
    }

    /// A share link's payload.
    pub fn share_payload(&self) -> String {
        project::share_payload(&self.inner.lock().unwrap())
    }

    /// Add a luminaire file (LDT, IES, ATLA): its item id.
    pub fn add_luminaire(&self, name: String, content: String, now: f64) -> String {
        let item = project::ProjectItem::new(
            &name,
            content,
            project::ItemKind::Luminaire,
            eulumdat_app::library::LibrarySource::LocalFile,
            now,
        );
        let id = item.id.clone();
        self.inner.lock().unwrap().add(item);
        id
    }
}
