//! A room from an IFC building model in the Interior designer: the shared
//! fragment `ifc-room` of eulumdat-app (the file read in the browser, a
//! storey and a room chosen); the designer takes the chosen room.

use eulumdat_app::screens::ifc_room::{intent, IfcRoom, IfcRoomChoice};
use eulumdat_app::ui::Effect as ShellEffect;
use leptos::prelude::*;

use super::fragment;

/// The sidebar's section "Room from an IFC model"; `on_take`: the planner
/// took a room (its outline and height, and what of its luminaires, their
/// photometry and its exits is wanted).
pub fn ifc_room(on_take: Callback<IfcRoomChoice>) -> AnyView {
    let screen = fragment(IfcRoom::hosted());
    screen.on_effect({
        let screen = screen.clone();
        move |effect| {
            if matches!(effect, ShellEffect::Intent { name, .. } if name == intent::TAKE_ROOM) {
                if let Some(choice) = screen.model(|m| m.choice()) {
                    on_take.run(choice);
                }
            }
        }
    });
    view! { <div class="zonal-sidebar-section ifc-room">{screen.view()}</div> }.into_any()
}
