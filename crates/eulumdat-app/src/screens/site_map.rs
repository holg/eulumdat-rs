//! The site map of the Outdoor designer: OpenStreetMap tiles under the plan
//! (`eulumdat::area::sitemap`), around a site found with the shell's place
//! picker or typed in. North is up; the site is the middle of the area.
//!
//! A fragment: the settings ([`SiteSettings`], in a designer's link as
//! `site=lat,lon`, `map=1`, `mapop=0.85`, `mapstyle=hot`), the sidebar's
//! section, and the drag that moves the map under the plan. The designer
//! draws the map ([`SiteSettings::map`]). The last site and the tile style
//! are kept between visits (stored values `site`, `site_style`).

use eulumdat::area::sitemap::STYLES;
use eulumdat::area::{SiteMap, TileStyle};

pub use super::light_scene::CAP_PLACE_PICKER;
use crate::ui::{fill, Cx, Env, LinkPairs, Opt, Screen, Ui};

/// What the fragment asks its host to do.
pub mod intent {
    /// Let the user find the site (close in, with a street map): the host
    /// answers with [`super::SiteMapPart::set_site`].
    pub const PICK_SITE: &str = "pick_site";
}

/// Stored values: the last site (`[lat, lon, "label"]`) and the tile style.
const SITE_KEY: &str = "site";
const STYLE_KEY: &str = "site_style";
/// Where a map starts before any site is known (Berlin).
pub const DEFAULT_SITE: (f64, f64) = (52.52, 13.40);

/// The site map's settings.
#[derive(Clone, Debug, PartialEq)]
pub struct SiteSettings {
    pub on: bool,
    /// Latitude and longitude of the site (the middle of the area).
    pub site: Option<(f64, f64)>,
    /// The place a picker named, if the site came from there.
    pub label: Option<String>,
    pub opacity: f64,
    /// Tile style key ([`STYLES`]).
    pub style: String,
    /// A drag on the plan moves the map (not the poles).
    pub moving: bool,
}

impl Default for SiteSettings {
    fn default() -> Self {
        Self {
            on: false,
            site: None,
            label: None,
            opacity: 0.85,
            style: STYLES[0].key.to_string(),
            moving: false,
        }
    }
}

impl SiteSettings {
    /// What was kept from the last visit: the site and the tile style.
    pub fn take_stored(&mut self, env: &Env) {
        let stored: Option<(f64, f64, String)> = env
            .stored(SITE_KEY)
            .and_then(|text| serde_json::from_str(text).ok());
        if let Some((lat, lon, label)) = stored {
            self.site = Some((lat, lon));
            self.label = Some(label).filter(|l| !l.is_empty());
        }
        if let Some(key) = env.stored(STYLE_KEY) {
            self.style = TileStyle::by_key(key).key.to_string();
        }
    }

    /// The settings a link names (`get` reads a key of a designer's link).
    pub fn take_link(&mut self, get: impl Fn(&str) -> Option<String>) {
        let site = get("site").and_then(|v| {
            let (a, b) = v.split_once(',')?;
            let (lat, lon): (f64, f64) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
            ((-85.0..=85.0).contains(&lat) && (-180.0..=180.0).contains(&lon)).then_some((lat, lon))
        });
        if site.is_some() {
            self.site = site;
            self.label = None;
        }
        if let Some(v) = get("map") {
            self.on = v == "1";
        }
        if let Some(v) = get("mapop").and_then(|v| v.parse::<f64>().ok()) {
            self.opacity = v.clamp(0.2, 1.0);
        }
        if let Some(key) = get("mapstyle") {
            self.style = TileStyle::by_key(&key).key.to_string();
        }
    }

    /// The map for an area whose middle is `anchor` (plan m), when shown.
    pub fn map(&self, anchor: (f64, f64)) -> Option<SiteMap> {
        if !self.on {
            return None;
        }
        let (lat, lon) = self.site?;
        Some(SiteMap {
            lat,
            lon,
            anchor,
            opacity: self.opacity,
            style: TileStyle::by_key(&self.style),
        })
    }

    /// The map is drawn under the plan.
    pub fn shown(&self) -> bool {
        self.on && self.site.is_some()
    }

    /// The link's keys (`None` while there is no site).
    pub fn link_query(&self) -> Option<String> {
        let (lat, lon) = self.site?;
        let mut q = format!("site={lat:.6},{lon:.6}");
        if self.on {
            q.push_str("&map=1");
        }
        if (self.opacity - 0.85).abs() > 1e-6 {
            q.push_str(&format!("&mapop={:.2}", self.opacity));
        }
        if self.style != STYLES[0].key {
            q.push_str(&format!("&mapstyle={}", self.style));
        }
        Some(q)
    }
}

/// A drag of the map: where it started on the plan (m) and the site then.
type MapDrag = ((f64, f64), (f64, f64));

/// The sidebar's section, and the map's drag.
#[derive(Clone, Debug, PartialEq)]
pub struct SiteMapPart {
    /// A designer draws the map.
    pub hosted: bool,
    pub s: SiteSettings,
    drag: Option<MapDrag>,
    /// The site is to be kept for the next visit (done in `derive`).
    keep: bool,
}

impl SiteMapPart {
    /// The part of a designer.
    pub fn hosted(settings: SiteSettings) -> Self {
        Self {
            hosted: true,
            s: settings,
            drag: None,
            keep: false,
        }
    }

    /// The settings as a designer's link has them.
    pub fn link_query(&self) -> Option<String> {
        self.s.link_query()
    }

    /// A site found with the shell's picker: its exact spot, its name. The
    /// map is shown.
    pub fn set_site(&mut self, lat: f64, lon: f64, label: Option<String>) {
        self.s.site = Some((lat.clamp(-85.0, 85.0), lon));
        self.s.label = label;
        self.s.on = true;
        self.keep = true;
    }

    /// A drag on the plan begins at `point` (plan m) while the map is
    /// being moved. `false`: the map is not moved now.
    pub fn drag_from(&mut self, point: (f64, f64)) -> bool {
        match (self.s.moving, self.s.site) {
            (true, Some(site)) => {
                self.drag = Some((point, site));
                true
            }
            _ => false,
        }
    }

    /// A drag of the map is going on.
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// The pointer is at `now` (plan m), the area's middle at `anchor`:
    /// the map follows it.
    pub fn drag_to(&mut self, now: (f64, f64), anchor: (f64, f64)) {
        let Some((start, (lat, lon))) = self.drag else {
            return;
        };
        let map = SiteMap {
            lat,
            lon,
            anchor,
            opacity: 1.0,
            style: STYLES[0],
        };
        let (dx, dy) = (now.0 - start.0, now.1 - start.1);
        self.s.site = Some(map.to_geo(anchor.0 - dx, anchor.1 - dy));
        self.s.label = None;
    }

    /// The drag is over: the site is kept.
    pub fn drag_end(&mut self) {
        if self.drag.take().is_some() {
            self.keep = true;
        }
    }
}

impl Screen for SiteMapPart {
    const ROUTE: &'static str = "site-map";

    /// A place the shell's globe gave (`data` named `place`): the site.
    fn data(&mut self, name: &str, data: &serde_json::Value, _cx: &mut Cx<'_, Self>) {
        if name == "place" {
            if let Ok(place) = serde_json::from_value::<super::light_scene::Place>(data.clone()) {
                self.set_site(place.lat, place.lon, Some(place.label));
            }
        }
    }

    fn open(env: &Env, link: &LinkPairs) -> Self {
        let mut settings = SiteSettings::default();
        settings.take_stored(env);
        settings.take_link(|key| link.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()));
        Self {
            hosted: false,
            s: settings,
            drag: None,
            keep: false,
        }
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        if std::mem::take(&mut self.keep) {
            if let Some((lat, lon)) = self.s.site {
                let label = self.s.label.clone().unwrap_or_default();
                if let Ok(text) = serde_json::to_string(&(lat, lon, label)) {
                    cx.store(SITE_KEY, Some(&text));
                }
            }
        }
    }

    fn link(&self) -> LinkPairs {
        if self.hosted {
            return Vec::new();
        }
        self.link_query()
            .unwrap_or_default()
            .split('&')
            .filter_map(|kv| kv.split_once('='))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.area_designer.sitemap;
        if !self.hosted {
            ui.screen().title(&t.title);
        }
        ui.section("sitemap", &t.title, |ui| {
            ui.toggle("show", &t.show, self.s.on)
                .on_change(|m, on, _| m.s.on = on);
            ui.hint(&t.desc).id("desc");
            if env.has(CAP_PLACE_PICKER) {
                ui.button("pick", &t.pick)
                    .on_press(|_, cx| cx.intent(intent::PICK_SITE));
            }
            ui.hint(match self.s.site {
                Some((lat, lon)) => fill(
                    &t.site,
                    &[(
                        "{place}",
                        match &self.s.label {
                            Some(label) => format!("{label} · {lat:.5}°, {lon:.5}°"),
                            None => format!("{lat:.5}°, {lon:.5}°"),
                        },
                    )],
                ),
                None => t.no_site.clone(),
            })
            .id("site")
            .fact(
                "site",
                self.s
                    .site
                    .map_or(String::new(), |(lat, lon)| format!("{lat:.6},{lon:.6}")),
            )
            .hook("site-map-site");
            let (lat, lon) = self.s.site.unwrap_or(DEFAULT_SITE);
            ui.grid(120.0, |ui| {
                ui.number("lat", &t.lat, lat)
                    .range(-85.0..=85.0)
                    .decimals(5)
                    .on_change(|m, v, _| {
                        let lon = m.s.site.map_or(DEFAULT_SITE.1, |s| s.1);
                        m.s.site = Some((v.clamp(-85.0, 85.0), lon));
                        m.s.label = None;
                        m.keep = true;
                    });
                ui.number("lon", &t.lon, lon)
                    .range(-180.0..=180.0)
                    .decimals(5)
                    .on_change(|m, v, _| {
                        let lat = m.s.site.map_or(DEFAULT_SITE.0, |s| s.0);
                        // (within the date line as typed, beyond it round)
                        let lon = if (-180.0..=180.0).contains(&v) {
                            v
                        } else {
                            (v + 180.0).rem_euclid(360.0) - 180.0
                        };
                        m.s.site = Some((lat, lon));
                        m.s.label = None;
                        m.keep = true;
                    });
            })
            .id("where");
            if !self.s.shown() {
                return;
            }
            ui.choice(
                "style",
                &t.style,
                &self.s.style,
                STYLES.iter().map(|s| Opt::new(s.key, s.label)).collect(),
            )
            .on_change(|m, key, cx| {
                m.s.style = TileStyle::by_key(key).key.to_string();
                cx.store(STYLE_KEY, Some(&m.s.style));
            });
            ui.slider("opacity", &t.opacity, self.s.opacity, 0.2..=1.0)
                .step(0.05)
                .shown_as(format!("{:.0} %", self.s.opacity * 100.0))
                .live()
                .on_change(|m, v, _| m.s.opacity = v);
            ui.button("move", if self.s.moving { &t.done } else { &t.move_map })
                .on_press(|m, _| {
                    m.s.moving = !m.s.moving;
                    m.drag = None;
                });
            if self.s.moving {
                ui.hint(&t.move_hint).id("move_hint");
            }
        })
        .hook("site-map");
    }
}

#[cfg(test)]
mod tests;
