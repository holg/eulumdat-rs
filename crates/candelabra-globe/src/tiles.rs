//! Detail tiles over the globe while zoomed in, as geodb-rs's own pages
//! show them: NASA GIBS imagery (plain latitude / longitude) or
//! OpenStreetMap (Web Mercator), a patch of tiles around the centre of
//! view at the level the screen needs, fetched beside the UI. The tiles
//! met are kept for the session (the services ask for it).

use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use geodb_globe::camera::OrbitCamera;
use geodb_globe::tiles::{level_for, tile_span, url, Projection, Window, SOURCES};

/// Pixels per side of a patch (about): 6 × 512 px tiles for GIBS, 8 × 256
/// px for OpenStreetMap.
const PATCH_PX: u32 = 3072;

/// Tiles per side of a patch of `px` pixel tiles.
fn patch_tiles(px: u32) -> u32 {
    (PATCH_PX / px.max(1)).clamp(4, 8) & !1
}

/// Tiles kept in memory (by URL).
const KEPT: usize = 400;

/// How the app names itself to the map services (their usage policies ask
/// for it; nothing about the user).
const USER_AGENT: &str = concat!(
    "Candelabra/",
    env!("CARGO_PKG_VERSION"),
    " (+https://candelabra.eu)"
);

/// A service the globe can show (geodb-rs's list), with whose it is.
#[derive(Clone, Debug, PartialEq)]
pub struct MapSource {
    pub key: &'static str,
    pub label: &'static str,
    pub credit: &'static str,
}

/// The services, in geodb-rs's order.
pub fn sources() -> Vec<MapSource> {
    SOURCES
        .iter()
        .map(|s| MapSource {
            key: s.key,
            label: s.label,
            credit: match s.projection {
                Projection::Mercator => "© OpenStreetMap contributors",
                Projection::Geographic => "Imagery: NASA EOSDIS GIBS",
            },
        })
        .collect()
}

/// What the tiles are doing.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    /// No map chosen.
    #[default]
    Off,
    /// The view is wider than the map's coarsest level: the globe's own
    /// picture is as sharp.
    Far,
    Loading,
    /// A patch is shown: its level, metres per pixel at the centre, tiles
    /// loaded of all.
    Shown {
        level: u8,
        metres: f64,
        loaded: usize,
        total: usize,
    },
    Failed(String),
}

/// A patch fetched and put together.
pub struct Patch {
    pub window: Window,
    /// RGBA, `size` × `size`, transparent where a tile is missing.
    pub rgba: Vec<u8>,
    pub size: u32,
    loaded: usize,
    total: usize,
    generation: u64,
}

/// The tiles of the session (by URL), and their order of arrival (the
/// oldest is dropped first).
type Kept = (HashMap<String, Arc<image::RgbaImage>>, VecDeque<String>);

fn kept() -> &'static Mutex<Kept> {
    static KEPT_TILES: OnceLock<Mutex<Kept>> = OnceLock::new();
    KEPT_TILES.get_or_init(Default::default)
}

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            .user_agent(USER_AGENT)
            .build()
            .into()
    })
}

/// The bytes at `url`, fetched with the app's name (the plan's map tiles,
/// see [`crate::remote`]).
pub(crate) fn bytes(url: &str) -> Result<Vec<u8>, String> {
    let mut response = agent().get(url).call().map_err(|e| e.to_string())?;
    response.body_mut().read_to_vec().map_err(|e| e.to_string())
}

/// One tile: kept, else fetched and decoded.
fn tile(url: &str) -> Result<Arc<image::RgbaImage>, String> {
    if let Some(t) = kept().lock().unwrap_or_else(|e| e.into_inner()).0.get(url) {
        return Ok(t.clone());
    }
    let mut response = agent().get(url).call().map_err(|e| e.to_string())?;
    let bytes = response
        .body_mut()
        .read_to_vec()
        .map_err(|e| e.to_string())?;
    let picture = image::load_from_memory(&bytes)
        .map_err(|e| e.to_string())?
        .to_rgba8();
    let picture = Arc::new(picture);
    let mut k = kept().lock().unwrap_or_else(|e| e.into_inner());
    if k.0.insert(url.to_string(), picture.clone()).is_none() {
        k.1.push_back(url.to_string());
        while k.1.len() > KEPT {
            if let Some(old) = k.1.pop_front() {
                k.0.remove(&old);
            }
        }
    }
    Ok(picture)
}

/// The patch of `window`: its tiles fetched (four at a time) and copied in.
fn fetch(source: usize, window: Window, date: &str, generation: u64) -> Result<Patch, String> {
    let s = &SOURCES[source];
    let size = window.size_px();
    let px = window.px;
    let mut rgba = vec![0u8; (size as usize) * (size as usize) * 4];
    let list = window.tiles();
    let total = list.len();
    let results: Vec<(u32, u32, Result<Arc<image::RgbaImage>, String>)> =
        std::thread::scope(|scope| {
            let chunks: Vec<_> = list.chunks(list.len().div_ceil(4).max(1)).collect();
            let handles: Vec<_> = chunks
                .into_iter()
                .map(|chunk| {
                    scope.spawn(move || {
                        chunk
                            .iter()
                            .map(|&(x, y, row, col)| {
                                (x, y, tile(&url(s, window.level, row, col, date)))
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|h| h.join().unwrap_or_default())
                .collect()
        });
    let mut loaded = 0;
    let mut error = None;
    for (x, y, picture) in results {
        let picture = match picture {
            Ok(p) => p,
            Err(e) => {
                error.get_or_insert(e);
                continue;
            }
        };
        loaded += 1;
        let (w, h) = (picture.width().min(px), picture.height().min(px));
        for row in 0..h {
            let from = (row * picture.width()) as usize * 4;
            let to = (((y * px + row) * size) + x * px) as usize * 4;
            let n = w as usize * 4;
            if to + n <= rgba.len() {
                rgba[to..to + n].copy_from_slice(&picture.as_raw()[from..from + n]);
            }
        }
    }
    if loaded == 0 {
        return Err(error.unwrap_or_else(|| "no tiles".into()));
    }
    Ok(Patch {
        window,
        rgba,
        size,
        loaded,
        total,
        generation,
    })
}

/// The level and the tiles per side of the patch for the view of `camera`
/// (`pixels` high): the level the screen needs, a level coarser while the
/// patch would not cover the view (all of it a little softer, rather than a
/// sharp square in the middle). None: the view is wider than the map's
/// coarsest level.
pub fn choose(source: usize, camera: &OrbitCamera, pixels: u32) -> Option<(u8, u32)> {
    let source = SOURCES.get(source)?;
    let ground_km = 2.0 * camera.altitude_km() * (f64::from(camera.fov_y) / 2.0).tan();
    let deg_per_px = ground_km / 111.32 / f64::from(pixels.max(1));
    let lat = camera.lat;
    let mut level = level_for(source, deg_per_px, lat)?;
    let n = patch_tiles(source.tile_px);
    let view_km = ground_km * f64::from(camera.aspect).max(1.0);
    let view_lon = view_km / (111.32 * lat.to_radians().cos().max(0.05));
    let span = |l: u8| {
        f64::from(n)
            * match source.projection {
                Projection::Geographic => tile_span(l),
                Projection::Mercator => 360.0 / f64::from(1u32 << l),
            }
    };
    while level > source.min_level && span(level) < view_lon * 1.05 {
        level -= 1;
    }
    Some((level, n))
}

/// Yesterday in UTC (the daily swaths of today may be incomplete).
fn yesterday() -> String {
    let day = jiff::Timestamp::now() - jiff::SignedDuration::from_hours(24);
    day.to_zoned(jiff::tz::TimeZone::UTC).date().to_string()
}

/// The detail tiles of one globe.
#[derive(Default)]
pub struct Tiles {
    source: Option<usize>,
    front: Option<Window>,
    loading: Option<Window>,
    generation: u64,
    job: Option<Receiver<Result<Patch, String>>>,
    pub state: State,
}

impl Tiles {
    /// Another service (or none); what is shown goes.
    pub fn set_source(&mut self, key: Option<&str>) -> bool {
        let source = key.and_then(|k| SOURCES.iter().position(|s| s.key == k));
        if source == self.source {
            return false;
        }
        self.source = source;
        self.generation += 1;
        self.front = None;
        self.loading = None;
        self.job = None;
        self.state = if source.is_some() {
            State::Far
        } else {
            State::Off
        };
        true
    }

    /// A patch is being fetched.
    pub fn loading(&self) -> bool {
        self.job.is_some()
    }

    /// The settled view's patch asked for when it needs another (another
    /// level, or the centre left the middle of the one shown). `pixels`:
    /// the picture's height. Whether the patch shown must go (the view is
    /// too wide for the map).
    pub fn plan(&mut self, camera: &OrbitCamera, pixels: u32) -> bool {
        let Some(si) = self.source else {
            return false;
        };
        if self.job.is_some() {
            return false;
        }
        let (lat, lon) = (camera.lat, camera.lon);
        let source = &SOURCES[si];
        let Some((level, n)) = choose(si, camera, pixels) else {
            self.state = State::Far;
            return self.front.take().is_some();
        };
        let fits = |w: &Window| w.level == level && w.centred_on(lat, lon);
        if self.front.as_ref().is_some_and(fits) || self.loading.as_ref().is_some_and(fits) {
            return false;
        }
        let window = Window::around(source, lat, lon, level, n);
        self.generation += 1;
        let generation = self.generation;
        self.loading = Some(window);
        self.state = State::Loading;
        let (tx, rx) = channel();
        let date = yesterday();
        std::thread::spawn(move || {
            let _ = tx.send(fetch(si, window, &date, generation));
        });
        self.job = Some(rx);
        false
    }

    /// A patch that arrived for the view asked last.
    pub fn take(&mut self, camera: &OrbitCamera) -> Option<Patch> {
        let rx = self.job.as_ref()?;
        let result = rx.try_recv().ok()?;
        self.job = None;
        self.loading = None;
        match result {
            Ok(patch) if patch.generation == self.generation => {
                self.state = State::Shown {
                    level: patch.window.level,
                    metres: patch.window.metres_per_px(camera.lat),
                    loaded: patch.loaded,
                    total: patch.total,
                };
                self.front = Some(patch.window);
                Some(patch)
            }
            Ok(_) => None,
            Err(e) => {
                self.state = State::Failed(e);
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(k: &str) -> usize {
        SOURCES.iter().position(|s| s.key == k).unwrap()
    }

    fn camera_at(lat: f64, lon: f64, dist: f64) -> OrbitCamera {
        let mut c = OrbitCamera::default();
        c.lat = lat;
        c.lon = lon;
        c.dist = dist;
        c.aspect = 1400.0 / 900.0;
        c
    }

    #[test]
    fn the_level_covers_the_view() {
        // Sydney from 10 km: OpenStreetMap at level 14, 8 x 8 tiles (as seen)
        let (level, n) = choose(key("osm"), &camera_at(-33.87, 151.21, 1.0015), 1800).unwrap();
        assert_eq!((level, n), (14, 8));
        // from 380 km: Blue Marble at its finest level, 6 x 6 tiles
        let (level, n) = choose(key("bluemarble"), &camera_at(51.76, 7.44, 1.06), 1800).unwrap();
        assert_eq!(n, 6);
        assert!(level <= 7, "{level}");
        // the whole earth: the globe's own picture
        assert!(choose(key("bluemarble"), &camera_at(30.0, 10.0, 3.2), 1800).is_none());
    }

    #[test]
    fn sources_and_states() {
        let all = sources();
        assert!(all
            .iter()
            .any(|s| s.key == "osm" && s.credit.contains("OpenStreetMap")));
        assert!(all
            .iter()
            .any(|s| s.key == "bluemarble" && s.credit.contains("NASA")));
        let mut t = Tiles::default();
        assert_eq!(t.state, State::Off);
        assert!(t.set_source(Some("osm")));
        assert_eq!(t.state, State::Far);
        assert!(!t.set_source(Some("osm")), "the same: nothing to do");
        assert!(t.set_source(Some("nowhere")), "unknown = none");
        assert_eq!(t.state, State::Off);
        // far out nothing is fetched
        assert!(t.set_source(Some("bluemarble")));
        assert!(!t.plan(&camera_at(30.0, 10.0, 3.2), 1800));
        assert!(!t.loading());
        assert_eq!(t.state, State::Far);
        assert!(USER_AGENT.starts_with("Candelabra/"));
        assert_eq!(patch_tiles(512), 6);
        assert_eq!(patch_tiles(256), 8);
    }
}
