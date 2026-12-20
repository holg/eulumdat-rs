//! What narrows a search in the product database beside its line: where a
//! luminaire is used, how it is mounted, protection, colour, emergency
//! luminaires, a 3D model. The index's search (`/api/tools/v1/search`) and
//! the calculation API's suggestions take them under the same names.
//!
//! Also here: a picked product's 3D body. An item that has one names its
//! GLDF file; the body is its first L3D model and goes to the luminaire in
//! work, so the Light scene draws it.

use crate::app::CandelabraExt;
use crate::ui::{Cx, Opt, Ui};

/// Which controls a host shows.
#[derive(Clone, Copy, PartialEq)]
pub enum Shown {
    /// Every filter (the product search).
    All,
    /// Light colour and the 3D model: a room sets the rest itself.
    Room,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filters {
    /// "", `interior` or `exterior`.
    pub environment: String,
    /// "", `recessed`, `surface`, `pendant`, `pole` or `freestanding`.
    pub mounting: String,
    /// "" or two digits: `44`.
    pub ip: String,
    /// "" or Ra: `80`.
    pub cri: String,
    /// "", `warm`, `neutral` or `cool`.
    pub cct: String,
    /// "", `none` or `only`.
    pub emergency: String,
    pub with_3d: bool,
}

/// The light colours' ranges (K), as EN 12464-1 names them.
fn cct_range(key: &str) -> (Option<u32>, Option<u32>) {
    match key {
        "warm" => (None, Some(3300)),
        "neutral" => (Some(3300), Some(5300)),
        "cool" => (Some(5300), None),
        _ => (None, None),
    }
}

impl Filters {
    /// Whether anything is set.
    pub fn any(&self) -> bool {
        *self != Self::default()
    }

    /// The filters as query parameters (`&name=value…`).
    pub fn query(&self, shown: Shown) -> String {
        let mut q = String::new();
        let mut add = |name: &str, value: &str| {
            if !value.is_empty() {
                q.push_str(&format!("&{name}={value}"));
            }
        };
        if shown == Shown::All {
            add("environment", &self.environment);
            add("mounting", &self.mounting);
            add("ip_min", &self.ip);
            add("cri_min", &self.cri);
            add(
                "emergency",
                match self.emergency.as_str() {
                    "none" => "false",
                    "only" => "true",
                    _ => "",
                },
            );
        }
        let (lo, hi) = cct_range(&self.cct);
        add("cct_min", &lo.map(|v| v.to_string()).unwrap_or_default());
        add("cct_max", &hi.map(|v| v.to_string()).unwrap_or_default());
        add("has_3d", if self.with_3d { "true" } else { "" });
        q
    }

    /// Takes a link's keys (`env`, `mount`, `ip`, `ra`, `cct`, `em`, `3d`).
    pub fn take_link(&mut self, get: impl Fn(&str) -> Option<String>) {
        let one_of = |key: &str, allowed: &[&str]| {
            get(key)
                .filter(|v| allowed.contains(&v.as_str()))
                .unwrap_or_default()
        };
        self.environment = one_of("env", &["interior", "exterior"]);
        self.mounting = one_of(
            "mount",
            &["recessed", "surface", "pendant", "pole", "freestanding"],
        );
        self.ip = one_of("ip", &["20", "44", "54", "65"]);
        self.cri = one_of("ra", &["80", "90"]);
        self.cct = one_of("cct", &["warm", "neutral", "cool"]);
        self.emergency = one_of("em", &["none", "only"]);
        self.with_3d = get("3d").as_deref() == Some("1");
    }

    /// The same keys, for a screen's link.
    pub fn link(&self) -> Vec<(String, String)> {
        [
            ("env", self.environment.as_str()),
            ("mount", self.mounting.as_str()),
            ("ip", self.ip.as_str()),
            ("ra", self.cri.as_str()),
            ("cct", self.cct.as_str()),
            ("em", self.emergency.as_str()),
            ("3d", if self.with_3d { "1" } else { "" }),
        ]
        .into_iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
    }

    /// The controls. `get` finds the filters in the host's model;
    /// `changed` runs after each change (a host searches again there).
    pub fn view<M: 'static>(
        &self,
        ui: &mut Ui<'_, M>,
        shown: Shown,
        get: fn(&mut M) -> &mut Filters,
        changed: fn(&mut M, &mut Cx<'_, M>),
    ) {
        let t = ui.env().locale.ui.products.clone();
        let key = |v: &str| if v.is_empty() { "any" } else { v }.to_string();
        let value = |key: &str| {
            if key == "any" {
                String::new()
            } else {
                key.to_string()
            }
        };
        if shown == Shown::All {
            ui.choice(
                "environment",
                &t.environment,
                &key(&self.environment),
                vec![
                    Opt::new("any", &t.any),
                    Opt::new("interior", &t.env_interior),
                    Opt::new("exterior", &t.env_exterior),
                ],
            )
            .segmented()
            .hook("products-environment")
            .on_change(move |m, k, cx| {
                get(m).environment = value(k);
                changed(m, cx);
            });
        }
        ui.grid(190.0, |ui| {
            if shown == Shown::All {
                ui.choice(
                    "mounting",
                    &t.mounting,
                    &key(&self.mounting),
                    vec![
                        Opt::new("any", &t.any),
                        Opt::new("recessed", &t.mounting_recessed),
                        Opt::new("surface", &t.mounting_surface),
                        Opt::new("pendant", &t.mounting_pendant),
                        Opt::new("pole", &t.mounting_pole),
                        Opt::new("freestanding", &t.mounting_freestanding),
                    ],
                )
                .on_change(move |m, k, cx| {
                    get(m).mounting = value(k);
                    changed(m, cx);
                });
                ui.choice(
                    "ip",
                    &t.ip_min,
                    &key(&self.ip),
                    vec![
                        Opt::new("any", &t.any),
                        Opt::new("20", "≥ IP20"),
                        Opt::new("44", "≥ IP44"),
                        Opt::new("54", "≥ IP54"),
                        Opt::new("65", "≥ IP65"),
                    ],
                )
                .on_change(move |m, k, cx| {
                    get(m).ip = value(k);
                    changed(m, cx);
                });
                ui.choice(
                    "cri",
                    &t.cri_min,
                    &key(&self.cri),
                    vec![
                        Opt::new("any", &t.any),
                        Opt::new("80", "Ra ≥ 80"),
                        Opt::new("90", "Ra ≥ 90"),
                    ],
                )
                .on_change(move |m, k, cx| {
                    get(m).cri = value(k);
                    changed(m, cx);
                });
            }
            ui.choice(
                "cct",
                &t.cct,
                &key(&self.cct),
                vec![
                    Opt::new("any", &t.any),
                    Opt::new("warm", &t.cct_warm),
                    Opt::new("neutral", &t.cct_neutral),
                    Opt::new("cool", &t.cct_cool),
                ],
            )
            .hook("products-cct")
            .on_change(move |m, k, cx| {
                get(m).cct = value(k);
                changed(m, cx);
            });
            if shown == Shown::All {
                ui.choice(
                    "emergency",
                    &t.emergency,
                    &key(&self.emergency),
                    vec![
                        Opt::new("any", &t.any),
                        Opt::new("none", &t.emergency_none),
                        Opt::new("only", &t.emergency_only),
                    ],
                )
                .on_change(move |m, k, cx| {
                    get(m).emergency = value(k);
                    changed(m, cx);
                });
            }
        })
        .id("filters");
        ui.toggle("with_3d", &t.with_3d, self.with_3d)
            .hook("products-with-3d")
            .on_change(move |m, on, cx| {
                get(m).with_3d = on;
                changed(m, cx);
            });
    }
}

/// Where a product's GLDF file is fetched: the index names it by a path
/// of its own site (`/gldfs/…`).
pub fn gldf_url(base: &str, gldf: &str) -> String {
    if gldf.starts_with("http://") || gldf.starts_with("https://") {
        return gldf.to_string();
    }
    // (an index named by a path of the app's own site: the same site)
    let origin = match base.find("://") {
        Some(at) => {
            let host_end = base[at + 3..].find('/').map_or(base.len(), |i| at + 3 + i);
            &base[..host_end]
        }
        None => "",
    };
    format!("{origin}/{}", gldf.trim_start_matches('/'))
}

/// The first 3D model (an L3D file) of a GLDF container, when it holds
/// geometry the Light scene can draw.
pub fn body_of(gldf: &[u8]) -> Option<Vec<u8>> {
    #[cfg(feature = "gldf")]
    {
        // (only a model the Light scene can draw: some files carry an
        // L3D without geometry)
        let l3d = eulumdat_scene::l3d::gldf_extract(gldf)?.l3d?;
        let source = eulumdat_scene::l3d::mesh_source_from_l3d(&l3d)?;
        eulumdat_scene::mesh::LuminaireMesh::from_source(&source)?;
        Some(l3d)
    }
    #[cfg(not(feature = "gldf"))]
    {
        let _ = gldf;
        None
    }
}

/// Whether this build reads 3D bodies at all.
pub const READS_BODIES: bool = cfg!(feature = "gldf");

/// The app's luminaire as it is now: what [`give_body`] is told later, so
/// a body that arrives after another luminaire was taken is dropped.
pub fn luminaire_mark<M>(cx: &Cx<'_, M>) -> u64 {
    cx.env.app.ldt().1
}

/// Gives the luminaire in work its 3D body, when it still is the one of
/// `mark`. `false`: the file holds no model, or another luminaire is in
/// work by now.
pub fn give_body<M>(cx: &mut Cx<'_, M>, mark: u64, gldf: &[u8]) -> bool {
    let Some(l3d) = body_of(gldf) else {
        return false;
    };
    if cx.env.app.ldt().1 != mark {
        return false;
    }
    let Some(luminaire) = cx.env.app.luminaire() else {
        return false;
    };
    cx.env.app.set_luminaire(luminaire.with_body(l3d));
    true
}
