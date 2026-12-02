//! The editor's Daylight & Sky tab: the shared screen `daylight-sky`
//! (eulumdat-app) with the globe to pick a place from, and its place and
//! moment in the address bar.

use eulumdat_app::screens::daylight::{intent, DaylightSky, Place, CAP_PLACE_PICKER};
use eulumdat_app::ui::Effect as ShellEffect;
use eulumdat_daylight::DstRule;
use leptos::prelude::*;

use super::fragment_with;
use crate::components::app::RtLinkParams;
use crate::components::location_picker::{GlobePicker, PickedPlace};

/// A place of the globe as the shared screens hold one.
pub(crate) fn place_of(picked: &PickedPlace) -> Place {
    let (utc, dst) = picked.clock();
    Place {
        label: picked.label(),
        lat: picked.lat,
        lon: picked.lon,
        utc: utc as f32,
        dst: match dst {
            DstRule::Eu => "eu",
            DstRule::Us => "us",
            DstRule::SouthernEu => "south",
            DstRule::None => "none",
        }
        .into(),
    }
}

/// The Daylight & Sky tab.
pub fn daylight_page() -> AnyView {
    // a link's place and moment (`skyplace=sydney&skydate=2026-01-03&…`);
    // without one, the place picked last on the globe is looked at
    let link = use_context::<RtLinkParams>()
        .map(|p| p.0.get_value())
        .unwrap_or_default();
    let mut model = DaylightSky::from_link(&super::env_now(), &link);
    model.page = true;
    let named = link
        .iter()
        .any(|(k, _)| matches!(k.as_str(), "skyplace" | "skylat"));
    if let Some(last) = PickedPlace::load_last() {
        let last = place_of(&last);
        if named {
            model.picked.get_or_insert(last);
        } else {
            model.set_place(last);
        }
    }
    let at = RwSignal::new({
        let place = model.place();
        (place.latitude_deg, place.longitude_deg)
    });
    let screen = fragment_with(model, &[CAP_PLACE_PICKER]);
    let relink = super::follow_link(&screen);

    // the globe: opened when the screen asks, its answer is the place
    let globe = RwSignal::new(false);
    screen.on_effect(move |effect| {
        if matches!(effect, ShellEffect::Intent { name, .. } if name == intent::PICK_PLACE) {
            globe.set(true);
        }
    });
    screen.on_change(move |m| {
        let place = m.place();
        let now = (place.latitude_deg, place.longitude_deg);
        if at.get_untracked() != now {
            at.set(now);
        }
    });
    let on_pick = {
        let screen = screen.clone();
        Callback::new(move |picked: PickedPlace| {
            let place = place_of(&picked);
            at.set((place.lat, place.lon));
            screen.update(|m| m.set_place(place));
            relink();
        })
    };
    view! {
        <div class="daylight-page">
            {screen.view()}
            <GlobePicker open=globe at=Signal::derive(move || at.get()) on_pick=on_pick />
        </div>
    }
    .into_any()
}
