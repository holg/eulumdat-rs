//! The geodb-rs globe in Candelabra's native apps.
//!
//! geodb-rs brings the globe (its renderer, the orbit camera, the earth
//! baked from Natural Earth coastlines and city lights) and the places of
//! its database (search, the cities around a point, their IANA time zones).
//! This crate is what both native shells need of it:
//!
//! - [`prepare`]: the database decoded and the earth baked, once per
//!   process (a few seconds: on a worker thread);
//! - [`Globe`]: the renderer on the shell's wgpu device, drawn into a
//!   texture view of the shell's (the egui app's texture, a layer's
//!   surface), the camera moved by the pointer, the cities around the
//!   centre of view;
//! - [`Host`]: drives the shared panel
//!   ([`eulumdat_app::screens::globe::GlobePanel`]): searches, flies, gives
//!   the place a tool asked for;
//! - [`zone`]: an IANA time zone as the app keeps it (standard UTC offset
//!   and the summer-time rule), with the bundled time-zone database.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use eulumdat_app::screens::globe::{intent, Found, GlobePanel, MapChoice, Spot, TileState};
use eulumdat_app::screens::light_scene::Place;
use geodb_globe::camera::OrbitCamera;
use geodb_globe::places::{self, Nearby};
use geodb_globe::render::Renderer;
use geodb_globe::{data, view};

/// The earth's texture as the globe takes it (made by [`prepare`]).
pub use geodb_globe::texture::EarthTexture;

pub mod remote;
pub mod tiles;

/// The relief (ETOPO 2022, 1024 x 512, gzipped) and the coastlines
/// (Natural Earth 1:50m, packed): see `assets/README.md`.
const ELEV: &[u8] = include_bytes!("../assets/elev.bin");
const COAST: &[u8] = include_bytes!("../assets/coast.bin");

/// What is drawn over the earth.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layers {
    /// A detail map's key (geodb-rs's tile sources); none = the globe's
    /// own picture only.
    pub map: Option<String>,
    pub shading: bool,
    pub isohypses: bool,
    pub coastlines: bool,
}

/// The earth texture's width (the renderer takes less when the device
/// cannot hold it).
const EARTH_WIDTH: u32 = 4096;

/// Cities listed around the centre (the first [`view::LABELS`] spread out
/// and named on the globe).
const AROUND: usize = 40;

static EARTH: OnceLock<Arc<EarthTexture>> = OnceLock::new();

/// The database decoded and the earth baked (made once; call it on a
/// worker thread, it takes a few seconds).
pub fn prepare() -> Arc<EarthTexture> {
    EARTH
        .get_or_init(|| Arc::new(data::bake_texture(data::db(), EARTH_WIDTH)))
        .clone()
}

/// Whether [`prepare`] has finished.
pub fn prepared() -> bool {
    EARTH.get().is_some()
}

/// Places for a search text (cities, regions, countries; nothing before
/// two characters or before the data is prepared).
pub fn search(text: &str, limit: usize) -> Vec<Found> {
    if !prepared() {
        return Vec::new();
    }
    places::search(data::db(), text, limit)
        .into_iter()
        .map(|t| Found {
            label: t.label,
            detail: t.detail,
            emoji: t.emoji,
            lat: t.lat,
            lon: t.lon,
            dist: t.dist,
        })
        .collect()
}

/// An IANA time zone as the app keeps it: the standard UTC offset (hours)
/// and the summer-time rule ("eu", "us", "south", "none"), as the web's
/// picker does with the browser's: standard = the lower of 15 January and
/// 15 July; summer in July = northern (North America's rule when it is on
/// by 20 March, else Europe's), in January = southern. An unknown zone:
/// the longitude's hour, no summer time.
pub fn zone(name: &str, lon: f64, year: i16) -> (f32, &'static str) {
    let fallback = ((lon / 15.0).round() as f32, "none");
    let Ok(tz) = jiff::tz::TimeZone::get(name) else {
        return fallback;
    };
    let at = |month: i8, day: i8| -> Option<f32> {
        let ts = jiff::civil::date(year, month, day)
            .at(12, 0, 0, 0)
            .to_zoned(jiff::tz::TimeZone::UTC)
            .ok()?
            .timestamp();
        Some(tz.to_offset(ts).seconds() as f32 / 3600.0)
    };
    let (Some(jan), Some(jul), Some(mar)) = (at(1, 15), at(7, 15), at(3, 20)) else {
        return fallback;
    };
    let standard = jan.min(jul);
    let rule = if (jan - jul).abs() < 1e-3 {
        "none"
    } else if jul > jan {
        if mar > standard + 1e-3 {
            "us"
        } else {
            "eu"
        }
    } else {
        "south"
    };
    (standard, rule)
}

/// The IANA zone in a place's `detail` ("NW · Europe/Berlin").
fn zone_of(detail: &str) -> &str {
    detail
        .split(" · ")
        .find(|part| part.contains('/'))
        .unwrap_or("")
}

/// The globe: the renderer on a shell's device, its camera, the cities
/// around the centre of view.
pub struct Globe {
    renderer: Renderer,
    pub camera: OrbitCamera,
    size: (u32, u32),
    /// Pixels per point (marker sizes).
    scale: f32,
    nearby: Option<Nearby>,
    selected: Option<usize>,
    /// The circle the cities were searched in (centre, radius km).
    query: Option<view::Query>,
    /// The cities are looked up again when the camera has settled.
    wants_query: bool,
    /// The picture differs from the last one drawn.
    changed: bool,
    /// The cities changed since the panel heard of them.
    told: bool,
    /// The layers asked for, and what of them is on the GPU.
    layers: Layers,
    relief_loaded: bool,
    coast_loaded: bool,
    pub tiles: tiles::Tiles,
}

impl Globe {
    /// On `device` for targets of `format` (`size` in pixels).
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        earth: Arc<EarthTexture>,
        size: (u32, u32),
        scale: f32,
    ) -> Self {
        let renderer = Renderer::new(device, queue, format, size, |_| (*earth).clone());
        let mut camera = OrbitCamera::default();
        camera.aspect = size.0.max(1) as f32 / size.1.max(1) as f32;
        Self {
            renderer,
            camera,
            size,
            scale,
            nearby: None,
            selected: None,
            query: None,
            wants_query: true,
            changed: true,
            told: false,
            layers: Layers::default(),
            relief_loaded: false,
            coast_loaded: false,
            tiles: tiles::Tiles::default(),
        }
    }

    /// The layers drawn over the earth (the data is loaded the first time
    /// it is asked for).
    pub fn set_layers(&mut self, layers: &Layers) {
        if *layers == self.layers {
            return;
        }
        if (layers.shading || layers.isohypses) && !self.relief_loaded {
            match geodb_globe::relief::heights(ELEV) {
                Ok(h) => {
                    self.renderer.set_relief(Some((
                        &h,
                        geodb_globe::relief::WIDTH,
                        geodb_globe::relief::HEIGHT,
                    )));
                    self.relief_loaded = true;
                }
                Err(e) => eprintln!("globe relief: {e}"),
            }
        }
        self.renderer.show_relief(layers.shading, layers.isohypses);
        if layers.coastlines && !self.coast_loaded {
            match geodb_globe::mini::unpack_coast(COAST) {
                Ok(rings) => {
                    let refs: Vec<&[geodb_globe::coast::Ring]> =
                        rings.iter().map(Vec::as_slice).collect();
                    self.renderer.set_coastlines(&refs);
                    self.coast_loaded = true;
                }
                Err(e) => eprintln!("globe coastlines: {e}"),
            }
        }
        self.renderer.show_coastlines(layers.coastlines);
        if self.tiles.set_source(layers.map.as_deref()) {
            self.renderer.set_patch(None);
        }
        self.layers = layers.clone();
        self.changed = true;
    }

    /// The target's size in pixels and the pixels per point.
    pub fn resize(&mut self, width: u32, height: u32, scale: f32) {
        let size = (width.max(1), height.max(1));
        if size != self.size || (scale - self.scale).abs() > 1e-3 {
            self.size = size;
            self.scale = scale;
            self.renderer.resize(size.0, size.1);
            self.camera.aspect = size.0 as f32 / size.1 as f32;
            self.changed = true;
        }
    }

    /// A drag by (dx, dy) points turns the globe under the pointer.
    pub fn drag(&mut self, dx: f64, dy: f64) {
        let h = f64::from(self.size.1) / f64::from(self.scale.max(0.1));
        self.camera.drag(dx, dy, h);
        self.wants_query = true;
        self.changed = true;
    }

    /// Multiplies the altitude (< 1 zooms in).
    pub fn zoom(&mut self, factor: f64) {
        self.camera.zoom(factor);
        self.wants_query = true;
        self.changed = true;
    }

    /// A tap at (x, y) points from the top left: flies there (zooms in a
    /// step on a double tap). The spot, when it is on the globe.
    pub fn tap(&mut self, x: f64, y: f64, double: bool) -> Option<(f64, f64)> {
        let (w, h) = (
            f64::from(self.size.0) / f64::from(self.scale.max(0.1)),
            f64::from(self.size.1) / f64::from(self.scale.max(0.1)),
        );
        let ndc = ((2.0 * x / w - 1.0) as f32, (1.0 - 2.0 * y / h) as f32);
        let (lat, lon) = self.camera.pick(ndc.0, ndc.1)?;
        let dist = self.camera.target_dist();
        let dist = if double {
            1.0 + (dist - 1.0) * 0.35
        } else {
            dist
        };
        self.fly_to(lat, lon, dist, true);
        Some((lat, lon))
    }

    /// Flies to (lat, lon); `dist` 0 keeps the altitude. `query`: the
    /// cities around are looked up there (not when a listed one is flown
    /// to: the list stays).
    pub fn fly_to(&mut self, lat: f64, lon: f64, dist: f64, query: bool) {
        let dist = if dist > 1.0 {
            dist
        } else {
            self.camera.target_dist()
        };
        self.camera.fly_to(lat, lon, dist);
        self.wants_query = query;
        self.changed = true;
    }

    /// The listed city drawn as chosen.
    pub fn select(&mut self, index: Option<usize>) {
        if self.selected != index {
            self.selected = index;
            self.changed = true;
        }
    }

    /// Advances the camera; looks up the cities when it has settled.
    /// Whether another frame is needed (the camera still moves).
    pub fn update(&mut self, dt_s: f64) -> bool {
        let moving = self.camera.update(dt_s);
        if moving {
            self.changed = true;
        }
        // the detail tiles of the settled view
        if let Some(patch) = self.tiles.take(&self.camera) {
            let view = self.renderer.patch_view(&patch.rgba, patch.size);
            self.renderer
                .set_patch(Some((view, patch.window.uniform())));
            self.changed = true;
        }
        if self.camera.is_settled() && self.tiles.plan(&self.camera, self.size.1) {
            self.renderer.set_patch(None);
            self.changed = true;
        }
        if self.wants_query && self.camera.is_settled() && prepared() {
            self.wants_query = false;
            let (lat, lon) = (self.camera.lat, self.camera.lon);
            let radius = self.camera.view_radius_km();
            let nearby = places::nearby(data::db(), lat, lon, radius, view::LABELS, AROUND);
            self.query = Some((lat, lon, radius));
            self.nearby = Some(nearby);
            self.selected = None;
            self.told = false;
            self.changed = true;
        }
        moving
    }

    /// Whether the picture differs from the last one drawn.
    pub fn changed(&self) -> bool {
        self.changed
    }

    /// The camera still glides, or the cities around are still to be
    /// looked up.
    pub fn busy(&self) -> bool {
        self.wants_query || !self.camera.is_settled() || !self.told
    }

    /// Detail tiles are on their way (the shell draws again when they come).
    pub fn loading_tiles(&self) -> bool {
        self.tiles.loading()
    }

    /// Draws into `target` (its format and the size given) and submits.
    pub fn render(&mut self, target: &wgpu::TextureView) {
        let markers = view::markers(self.nearby.as_ref(), self.selected, self.query, self.scale);
        self.renderer.set_markers(&markers);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64() * 1000.0)
            .unwrap_or(0.0);
        let scene = view::scene(self.query, now);
        self.renderer.render(target, &self.camera, &scene);
        self.changed = false;
    }

    /// The names of the leading cities at their place on the picture (in
    /// points from the top left), for the shell to write over it.
    pub fn labels(&self) -> Vec<(String, f32, f32)> {
        let Some(n) = &self.nearby else {
            return Vec::new();
        };
        let (w, h) = (
            self.size.0 as f32 / self.scale.max(0.1),
            self.size.1 as f32 / self.scale.max(0.1),
        );
        n.places
            .iter()
            .take(n.highlights)
            .filter_map(|p| {
                let (x, y) = self.camera.project(p.lat, p.lon)?;
                Some((p.name.clone(), (x + 1.0) / 2.0 * w, (1.0 - y) / 2.0 * h))
            })
            .collect()
    }

    /// The cities around (for the panel), their zones as the app keeps
    /// them (`zones` remembers the ones met).
    fn spots(&self, zones: &mut HashMap<String, (f32, &'static str)>, year: i16) -> Vec<Spot> {
        let Some(n) = &self.nearby else {
            return Vec::new();
        };
        n.places
            .iter()
            .map(|p| {
                let tz = zone_of(&p.detail).to_string();
                let (utc, dst) = *zones
                    .entry(tz.clone())
                    .or_insert_with(|| zone(&tz, p.lon, year));
                Spot {
                    name: p.name.clone(),
                    region: p.state.clone(),
                    country: p.country.clone(),
                    emoji: p.emoji.clone(),
                    lat: p.lat,
                    lon: p.lon,
                    dist_km: p.dist_km,
                    timezone: tz,
                    utc,
                    dst: dst.to_string(),
                }
            })
            .collect()
    }
}

/// What a tool's question for a place came to.
#[derive(Clone, Debug, PartialEq)]
pub enum Picked {
    /// "Use this place".
    Place(Place),
    /// Closed without one.
    Cancelled,
}

/// What a shell keeps besides the panel: the globe (once the shell made
/// it on its device), the search last run, the zones met.
pub struct Host {
    pub globe: Option<Globe>,
    searched: String,
    zones: HashMap<String, (f32, &'static str)>,
    year: i16,
}

impl Default for Host {
    fn default() -> Self {
        let year = jiff::Timestamp::now()
            .to_zoned(jiff::tz::TimeZone::UTC)
            .year();
        Self {
            globe: None,
            searched: String::new(),
            zones: HashMap::new(),
            year,
        }
    }
}

impl Host {
    /// After the panel's events: its search text run, its choice drawn.
    /// Whether the panel changed.
    pub fn follow(&mut self, panel: &mut GlobePanel) -> bool {
        if let Some(g) = self.globe.as_mut() {
            if let Some([lat, lon, dist]) = panel.start.take() {
                g.fly_to(lat, lon, dist, true);
            }
            g.select(panel.chosen);
            g.set_layers(&Layers {
                map: (!panel.map.is_empty()).then(|| panel.map.clone()),
                shading: panel.shading,
                isohypses: panel.isohypses,
                coastlines: panel.coastlines,
            });
        }
        if panel.query != self.searched && prepared() {
            self.searched = panel.query.clone();
            panel.found = search(&panel.query, 12);
            return true;
        }
        false
    }

    /// An intent of the panel: `Some` when a place was chosen for the
    /// tool that asked, or the question closed.
    pub fn intent(&mut self, name: &str, arg: &serde_json::Value) -> Option<Picked> {
        match name {
            intent::FLY => {
                let num = |k: &str| arg.get(k).and_then(serde_json::Value::as_f64);
                if let (Some(lat), Some(lon), Some(g)) =
                    (num("lat"), num("lon"), self.globe.as_mut())
                {
                    let dist = num("dist").unwrap_or(0.0);
                    // (a listed city keeps the list; a search result asks anew)
                    g.fly_to(lat, lon, dist, dist > 1.0);
                }
                None
            }
            intent::USE => serde_json::from_value::<Place>(arg.get("place")?.clone())
                .ok()
                .map(Picked::Place),
            intent::CANCEL => Some(Picked::Cancelled),
            _ => None,
        }
    }

    /// After a frame: the panel hears of the centre, the cities around and
    /// whether the globe is ready. Whether the panel changed.
    pub fn publish(&mut self, panel: &mut GlobePanel) -> bool {
        let ready = prepared() && self.globe.is_some();
        let mut changed = panel.ready != ready;
        panel.ready = ready;
        if panel.maps.is_empty() {
            panel.maps = tiles::sources()
                .into_iter()
                .map(|s| MapChoice {
                    key: s.key.into(),
                    label: s.label.into(),
                    credit: s.credit.into(),
                })
                .collect();
            changed = true;
        }
        if let Some(g) = self.globe.as_ref() {
            let state = match &g.tiles.state {
                tiles::State::Off => TileState::Off,
                tiles::State::Far => TileState::Far,
                tiles::State::Loading => TileState::Loading,
                tiles::State::Shown {
                    level,
                    metres,
                    loaded,
                    total,
                } => TileState::Shown {
                    level: *level,
                    metres: *metres,
                    loaded: *loaded,
                    total: *total,
                },
                tiles::State::Failed(e) => TileState::Failed(e.clone()),
            };
            if panel.tiles != state {
                panel.tiles = state;
                changed = true;
            }
        }
        let Some(g) = self.globe.as_mut() else {
            return changed;
        };
        let alt = g.camera.altitude_km();
        let centre = [g.camera.lat, g.camera.lon, alt];
        // (to the panel's precision: a gliding camera does not redraw it
        // for every hundredth of a degree)
        let [lat, lon, was_alt] = panel.centre;
        let moved = (centre[0] - lat).abs() > 0.005
            || (centre[1] - lon).abs() > 0.005
            || (alt - was_alt).abs() > 0.005 * was_alt.max(1.0);
        if moved {
            panel.centre = centre;
            changed = true;
        }
        if !g.told {
            g.told = true;
            let year = self.year;
            panel.around = g.spots(&mut self.zones, year);
            panel.chosen = None;
            changed = true;
        }
        changed
    }
}

#[cfg(test)]
mod tests;
