//! Parts of the Interior designer that are shared screens (eulumdat-app),
//! hosted inside the older designer until it is one itself.

use std::sync::Arc;

use eulumdat::zonal::{Room, ZonalResult};
use eulumdat::Eulumdat;
use eulumdat_app::observer::InteriorComparison;
use eulumdat_app::screens::interior_observer::InteriorObserver;
use eulumdat_spectrum::observer::NetReference;
use leptos::prelude::*;

use super::fragment;

/// What the designer shares with its observer panel: the design, and the
/// panel's settings, which the designer keeps (its link, its report).
#[derive(Clone, Copy)]
pub struct ObserverLinks {
    pub ldc: ReadSignal<Eulumdat>,
    pub room: Signal<Room>,
    pub design: Memo<ZonalResult>,
    pub hours: RwSignal<f64>,
    pub reference: RwSignal<NetReference>,
    pub u0: RwSignal<f64>,
    /// The comparison goes into the designer's report.
    pub include: RwSignal<bool>,
    /// Open (link key `obs=1`).
    pub open: RwSignal<bool>,
    /// The comparison, while the panel is open or goes into the report.
    pub comparison: RwSignal<Option<InteriorComparison>>,
}

/// The observer comparison under the Interior designer's results (the
/// shared screen `interior-observer`, on the app's luminaire's spectrum).
pub fn interior_observer(links: ObserverLinks) -> AnyView {
    let ObserverLinks {
        ldc,
        room,
        design,
        hours,
        reference,
        u0,
        include,
        open,
        comparison,
    } = links;
    let mut model = InteriorObserver::hosted();
    model.hours = hours.get_untracked();
    model.reference = reference.get_untracked();
    model.u0 = u0.get_untracked();
    model.include = include.get_untracked();
    model.open = open.get_untracked();
    let screen = fragment(model);

    // what the panel found goes to the designer: its settings, its result
    let told = {
        let screen = screen.clone();
        move || {
            let (h, r, u, i, o, c) = screen.model(|m| {
                (
                    m.hours,
                    m.reference,
                    m.u0,
                    m.include,
                    m.open,
                    m.comparison().cloned(),
                )
            });
            if hours.get_untracked() != h {
                hours.set(h);
            }
            if reference.get_untracked() != r {
                reference.set(r);
            }
            if u0.get_untracked() != u {
                u0.set(u);
            }
            if include.get_untracked() != i {
                include.set(i);
            }
            if open.get_untracked() != o {
                open.set(o);
            }
            if comparison.with_untracked(|now| *now != c) {
                comparison.set(c);
            }
        }
    };
    screen.on_event(told.clone());
    // the designer's luminaire, room and design
    let ldt = Memo::new(move |_| Arc::new(ldc.get()));
    Effect::new({
        let (screen, told) = (screen.clone(), told.clone());
        move |_| {
            let (ldt, room, design) = (ldt.get(), room.get(), Arc::new(design.get()));
            screen.update(move |m| m.show(ldt, room, design));
            told();
        }
    });
    // a link that opens the panel also brings it into view
    if open.get_untracked() {
        set_timeout(
            || {
                if let Some(panel) = web_sys::window()
                    .and_then(|w| w.document())
                    .and_then(|d| d.query_selector(".observer-panel").ok().flatten())
                {
                    panel.scroll_into_view();
                }
            },
            std::time::Duration::from_millis(2500),
        );
    }
    view! { <div class="interior-observer">{screen.view()}</div> }.into_any()
}
