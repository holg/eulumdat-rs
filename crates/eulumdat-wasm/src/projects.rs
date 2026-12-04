//! Projects in the web app: the model and file format come from
//! [`eulumdat_app::project`] (shared with the native apps); this module
//! keeps them in the browser. User projects live in IndexedDB
//! (`static/projects-store.js`, one JSON record per project). The id of the
//! current project is kept in localStorage ([`CURRENT_KEY`]); the Demo
//! project's last template too ([`DEMO_LUMINAIRE_KEY`]); the old library is
//! moved into a project once ([`MIGRATED_KEY`]).

pub use eulumdat_app::project::*;

/// localStorage key with the id of the current project.
pub const CURRENT_KEY: &str = "eulumdat_current_project";
/// localStorage key with the id of the template last opened in the Demo.
pub const DEMO_LUMINAIRE_KEY: &str = "eulumdat_demo_luminaire";
/// localStorage flag: the old library was moved into a project.
pub const MIGRATED_KEY: &str = "eulumdat_library_migrated";

#[cfg(target_arch = "wasm32")]
mod store_js {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_name = projectsAll, catch)]
        pub async fn projects_all() -> Result<JsValue, JsValue>;
        #[wasm_bindgen(js_name = projectsPut, catch)]
        pub async fn projects_put(id: &str, json: &str) -> Result<JsValue, JsValue>;
        #[wasm_bindgen(js_name = projectsDelete, catch)]
        pub async fn projects_delete(id: &str) -> Result<JsValue, JsValue>;
    }
}

/// `static/projects-store.js` is loaded (without it projects are kept in
/// memory only; never call into a missing global).
#[cfg(target_arch = "wasm32")]
fn store_available() -> bool {
    web_sys::window().is_some_and(|w| {
        js_sys::Reflect::get(&w, &"projectsPut".into()).is_ok_and(|f| f.is_function())
    })
}

/// All stored projects (empty if IndexedDB is not available).
#[cfg(target_arch = "wasm32")]
pub async fn load_all() -> Vec<Project> {
    if !store_available() {
        web_sys::console::error_1(&"projects: projects-store.js is not loaded".into());
        return Vec::new();
    }
    let Ok(v) = store_js::projects_all().await else {
        web_sys::console::error_1(&"projects: could not read IndexedDB".into());
        return Vec::new();
    };
    js_sys::Array::from(&v)
        .iter()
        .filter_map(|x| x.as_string())
        .filter_map(|s| serde_json::from_str::<Project>(&s).ok())
        .collect()
}

/// Write a project (not the demo).
#[cfg(target_arch = "wasm32")]
pub async fn save(p: &Project) {
    if p.is_demo() || !store_available() {
        return;
    }
    let Ok(json) = serde_json::to_string(p) else {
        return;
    };
    if let Err(e) = store_js::projects_put(&p.id, &json).await {
        web_sys::console::error_1(&format!("projects: write failed: {e:?}").into());
    }
}

/// Delete a stored project.
#[cfg(target_arch = "wasm32")]
pub async fn delete(id: &str) {
    if !store_available() {
        return;
    }
    if let Err(e) = store_js::projects_delete(id).await {
        web_sys::console::error_1(&format!("projects: delete failed: {e:?}").into());
    }
}

/// The app's projects ([`eulumdat_app::projects::Projects`], what every
/// screen works on) kept in this browser: each project a record in
/// IndexedDB, the one in use in localStorage. IndexedDB answers later, so
/// the projects are read before ([`load_all`]) and handed in; writes go
/// out beside the UI in the order they were made.
#[cfg(target_arch = "wasm32")]
pub struct WebStorage {
    loaded: std::sync::Mutex<Vec<Project>>,
    /// The project in use to start with (`None`: the Demo; a link may ask
    /// for it without it being written).
    current: Option<String>,
}

#[cfg(target_arch = "wasm32")]
impl WebStorage {
    pub fn new(loaded: Vec<Project>, current: Option<String>) -> Self {
        Self {
            loaded: std::sync::Mutex::new(loaded),
            current,
        }
    }
}

#[cfg(target_arch = "wasm32")]
impl eulumdat_app::projects::Storage for WebStorage {
    fn load(&self) -> Vec<Project> {
        std::mem::take(&mut *self.loaded.lock().unwrap_or_else(|e| e.into_inner()))
    }

    fn save(&self, project: &Project) -> Result<(), String> {
        let p = project.clone();
        wasm_bindgen_futures::spawn_local(async move { save(&p).await });
        Ok(())
    }

    fn delete(&self, id: &str) -> Result<(), String> {
        let id = id.to_string();
        wasm_bindgen_futures::spawn_local(async move { delete(&id).await });
        Ok(())
    }

    fn current(&self) -> Option<String> {
        self.current.clone()
    }

    fn set_current(&self, id: &str) {
        save_current_id(id);
    }
}

/// Id of the current project from localStorage.
#[cfg(target_arch = "wasm32")]
pub fn load_current_id() -> Option<String> {
    web_sys::window()?
        .local_storage()
        .ok()??
        .get_item(CURRENT_KEY)
        .ok()?
}

#[cfg(target_arch = "wasm32")]
pub fn save_current_id(id: &str) {
    if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = s.set_item(CURRENT_KEY, id);
    }
}

/// Id of the template last opened while the Demo project was shown.
#[cfg(target_arch = "wasm32")]
pub fn load_demo_luminaire() -> Option<String> {
    web_sys::window()?
        .local_storage()
        .ok()??
        .get_item(DEMO_LUMINAIRE_KEY)
        .ok()?
}

#[cfg(target_arch = "wasm32")]
pub fn save_demo_luminaire(template_id: &str) {
    if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = s.set_item(DEMO_LUMINAIRE_KEY, template_id);
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_demo_luminaire() -> Option<String> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save_demo_luminaire(_template_id: &str) {}

/// The old library was already moved into a project.
#[cfg(target_arch = "wasm32")]
pub fn library_migrated() -> bool {
    web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .and_then(|s| s.get_item(MIGRATED_KEY).ok().flatten())
        .is_some()
}

#[cfg(target_arch = "wasm32")]
pub fn set_library_migrated() {
    if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = s.set_item(MIGRATED_KEY, "1");
    }
}
