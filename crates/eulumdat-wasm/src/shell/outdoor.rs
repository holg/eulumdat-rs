//! Parts of the Outdoor designer that are shared fragments of eulumdat-app:
//! the site map (`site-map`: its settings, the drag that moves the map
//! under the plan) and the natural light (`natural-light`: sun, twilight
//! sky or moon at a place and a moment, and what it adds to the luminaires'
//! light). The globe to find a site or a place with is the web's own.

use std::sync::Arc;

use eulumdat_app::screens::natural_light::{self, NaturalLight, NaturalLightResults};
use eulumdat_app::screens::site_map::{self, SiteMapPart, SiteSettings, DEFAULT_SITE};
use eulumdat_app::ui::Effect as ShellEffect;
use leptos::prelude::*;

use super::daylight::place_of;
use super::{fragment, fragment_with};
use crate::components::location_picker::{GlobePicker, PickedPlace};
use crate::screen::ScreenHandle;

const CAPS: &[&str] = &[site_map::CAP_PLACE_PICKER];
const REQUEST_KEY: &str = "eulumdat_sitemap_request";

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

/// Ask the Outdoor designer to show its site map when it opens next (the
/// dashboard's "Site map" tile, `#tab=maps`).
pub fn request_site_map() {
    if let Some(s) = storage() {
        let _ = s.set_item(REQUEST_KEY, "1");
    }
}

/// Whether the site map was asked for (the request is used up).
fn take_request() -> bool {
    let Some(s) = storage() else {
        return false;
    };
    let asked = s.get_item(REQUEST_KEY).ok().flatten().is_some();
    let _ = s.remove_item(REQUEST_KEY);
    asked
}

/// The site map's settings as a designer starts with them: the last site
/// and tile style of this browser, then the link's keys (`get` reads one);
/// shown when the link says so or the map was asked for.
fn site_settings(get: impl Fn(&str) -> Option<String>) -> SiteSettings {
    let mut settings = SiteSettings::default();
    settings.take_stored(&super::env_now());
    settings.take_link(get);
    if take_request() {
        settings.on = true;
    }
    settings
}

/// The site of an outdoor design: where it is on the map, and the natural
/// light there.
pub struct OutdoorSite {
    pub map: SiteMapHost,
    pub moon: NaturalLightHost,
    /// The site map's settings as they are (the designer draws the map).
    pub state: RwSignal<SiteSettings>,
    /// The settings as the designer's link has them.
    pub link: RwSignal<Option<String>>,
}

/// The site map and the natural light of a designer (`get` reads a key of
/// its link). A place found for the map is the moon's place too.
pub fn outdoor_site(get: impl Fn(&str) -> Option<String>) -> OutdoorSite {
    let state = RwSignal::new(site_settings(get));
    let link = RwSignal::new(None::<String>);
    let moon = natural_light_part();
    let on_pick = {
        let moon = moon.clone();
        Callback::new(move |place: PickedPlace| moon.set_place(&place))
    };
    OutdoorSite {
        map: site_map_part(SiteMapLinks {
            state,
            link,
            on_pick,
        }),
        moon,
        state,
        link,
    }
}

/// What the site map writes for its designer.
struct SiteMapLinks {
    state: RwSignal<SiteSettings>,
    link: RwSignal<Option<String>>,
    /// A place was found on the globe (others take it too: the moon).
    on_pick: Callback<PickedPlace>,
}

/// The site map of a designer.
#[derive(Clone)]
pub struct SiteMapHost {
    screen: ScreenHandle<SiteMapPart>,
    sync: Arc<dyn Fn() + Send + Sync>,
    state: RwSignal<SiteSettings>,
    globe: RwSignal<bool>,
    on_pick: Callback<PickedPlace>,
}

impl SiteMapHost {
    /// The sidebar's section, and the globe to find the site with.
    pub fn view(&self) -> AnyView {
        let (screen, sync, state, on_pick) = (
            self.screen.clone(),
            self.sync.clone(),
            self.state,
            self.on_pick,
        );
        let at = Signal::derive(move || state.with(|s| s.site.unwrap_or(DEFAULT_SITE)));
        let picked = Callback::new(move |place: PickedPlace| {
            // the exact spot looked at, the place's name
            let (lat, lon) = place.view.unwrap_or((place.lat, place.lon));
            let label = place.label();
            screen.update(move |m| m.set_site(lat, lon, Some(label)));
            sync();
            on_pick.run(place);
        });
        view! {
            <div class="zonal-sidebar-section site-map">{self.screen.view()}</div>
            <GlobePicker open=self.globe street=true at=at on_pick=picked />
        }
        .into_any()
    }

    /// A drag on the plan begins at `point` (plan m). `false`: the map is
    /// not being moved, the drag is the designer's.
    pub fn drag_from(&self, point: (f64, f64)) -> bool {
        if !self.screen.model(|m| m.s.moving && m.s.site.is_some()) {
            return false;
        }
        self.screen.update(move |m| {
            m.drag_from(point);
        });
        true
    }

    /// A drag of the map is going on.
    pub fn dragging(&self) -> bool {
        self.screen.model(|m| m.dragging())
    }

    /// The pointer is at `now` (plan m), the area's middle at `anchor`.
    pub fn drag_to(&self, now: (f64, f64), anchor: (f64, f64)) {
        self.screen.update(move |m| m.drag_to(now, anchor));
        (self.sync)();
    }

    /// The pointer was let go (or left the plan).
    pub fn drag_end(&self) {
        if self.dragging() {
            self.screen.update(|m| m.drag_end());
            (self.sync)();
        }
    }
}

/// The site map of a designer: its section for the sidebar, and its
/// settings written into the designer's signals.
fn site_map_part(links: SiteMapLinks) -> SiteMapHost {
    let SiteMapLinks {
        state,
        link,
        on_pick,
    } = links;
    let settings = state.get_untracked();
    // asked for the map without a site: straight to the globe
    let globe = RwSignal::new(settings.on && settings.site.is_none());
    let screen = fragment_with(SiteMapPart::hosted(settings), CAPS);
    let sync: Arc<dyn Fn() + Send + Sync> = Arc::new({
        let screen = screen.clone();
        move || {
            let (now, query) = screen.model(|m| (m.s.clone(), m.link_query()));
            if state.try_with_untracked(|s| *s != now).unwrap_or(false) {
                let _ = state.try_set(now);
            }
            if link.try_get_untracked().flatten() != query {
                let _ = link.try_set(query);
            }
        }
    });
    screen.on_event({
        let sync = sync.clone();
        move || sync()
    });
    screen.on_effect(move |effect| {
        if matches!(effect, ShellEffect::Intent { name, .. } if name == site_map::intent::PICK_SITE)
        {
            globe.set(true);
        }
    });
    sync();
    SiteMapHost {
        screen,
        sync,
        state,
        globe,
        on_pick,
    }
}

/// The natural light of a designer.
#[derive(Clone)]
pub struct NaturalLightHost {
    screen: ScreenHandle<NaturalLight>,
    /// The natural light on open ground (lx) while the part is on.
    ground: RwSignal<Option<f64>>,
    globe: RwSignal<bool>,
    /// Where the globe starts.
    at: RwSignal<(f64, f64)>,
}

impl NaturalLightHost {
    /// The sidebar's section, and the globe to pick the place on.
    pub fn sidebar(&self) -> AnyView {
        let host = self.clone();
        let picked = Callback::new(move |place: PickedPlace| host.set_place(&place));
        view! {
            <div class="zonal-sidebar-section natural-light">{self.screen.view()}</div>
            <GlobePicker open=self.globe at=self.at.into() on_pick=picked />
        }
        .into_any()
    }

    /// What the natural light adds to the luminaires' minimum and average
    /// (`stats`, lx) for the `target` minimum: the block under their
    /// statistics.
    pub fn results(&self, stats: Signal<(f64, f64)>, target: Signal<f64>) -> AnyView {
        let screen = fragment(NaturalLightResults::default());
        let ground = self.ground;
        Effect::new({
            let screen = screen.clone();
            move |_| {
                let (lux, (min, avg), target) = (ground.get(), stats.get(), target.get());
                screen.update(move |m| {
                    m.ground_lux = lux;
                    m.min_lux = min;
                    m.avg_lux = avg;
                    m.target = target;
                });
            }
        });
        view! { <div class="natural-light-results">{screen.view()}</div> }.into_any()
    }

    /// A place picked on the globe (here, or for the site map).
    pub fn set_place(&self, picked: &PickedPlace) {
        let place = place_of(picked);
        self.at.set((place.lat, place.lon));
        self.screen.update(move |m| m.set_place(place));
        self.told();
    }

    /// What the sky gives goes to the results.
    fn told(&self) {
        let lux = self.screen.model(|m| m.ground_lux());
        if self.ground.try_get_untracked() != Some(lux) {
            let _ = self.ground.try_set(lux);
        }
    }
}

/// The natural light of a designer; the place is the one picked last on
/// the globe.
fn natural_light_part() -> NaturalLightHost {
    let place = PickedPlace::load_last().map(|p| place_of(&p));
    let at = RwSignal::new(place.as_ref().map_or(DEFAULT_SITE, |p| (p.lat, p.lon)));
    let host = NaturalLightHost {
        screen: fragment_with(NaturalLight::hosted(place), CAPS),
        ground: RwSignal::new(None),
        globe: RwSignal::new(false),
        at,
    };
    host.screen.on_event({
        let host = host.clone();
        move || host.told()
    });
    let globe = host.globe;
    host.screen.on_effect(move |effect| {
        if matches!(effect, ShellEffect::Intent { name, .. } if name == natural_light::intent::PICK_PLACE)
        {
            globe.set(true);
        }
    });
    host
}
