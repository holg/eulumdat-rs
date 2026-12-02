//! The editor's Compare tab: luminaires are compared by the shared screen
//! `compare` (eulumdat-app), sensors by the older comparison until it has
//! moved. What to compare with comes from the project (its luminaires; the
//! bundled templates in the Demo).

use eulumdat_app::app::Luminaire;
use eulumdat_app::screens::compare::{intent, Compare, Mode, Other};
use eulumdat_app::ui::Effect as ShellEffect;
use leptos::prelude::*;

use super::fragment;
use crate::components::projects_ui::{self, EntrySource};
use crate::components::sensor_compare::{link_wants_sensors, CompareRequests, SensorCompare};
use crate::components::templates::{Template, TemplateFormat, ALL_TEMPLATES};
use crate::projects::ItemKind;

/// A bundled template as a luminaire, named as the template is.
pub fn template_luminaire(template: &Template) -> Option<Luminaire> {
    let content = eulumdat_wasm_templates::get_template_content(template.id)?;
    match template.format {
        TemplateFormat::Ldt => eulumdat::Eulumdat::parse(&content)
            .ok()
            .map(|ldt| Luminaire::from_ldt(template.name, ldt)),
        TemplateFormat::IesLm63 => eulumdat::IesParser::parse(&content)
            .ok()
            .map(|ldt| Luminaire::from_ldt(template.name, ldt)),
        TemplateFormat::AtlaXml | TemplateFormat::AtlaJson => eulumdat::atla::parse(&content)
            .ok()
            .map(|doc| Luminaire::from_doc(template.name, doc)),
    }
}

/// The project's luminaires as what the screen offers to compare with: an
/// id that says where each comes from, and its name.
fn others() -> Vec<Other> {
    let Some(projects) = projects_ui::ctx() else {
        return Vec::new();
    };
    projects
        .entries()
        .into_iter()
        .filter(|e| e.kind == ItemKind::Luminaire)
        .filter_map(|e| match e.source {
            EntrySource::Template(i) => ALL_TEMPLATES.get(i).map(|t| Other {
                id: format!("tpl:{}", t.id),
                name: t.name.to_string(),
            }),
            EntrySource::Item(id) => Some(Other {
                id: format!("item:{id}"),
                name: e.name,
            }),
            EntrySource::DemoSensor => None,
        })
        .collect()
}

/// The luminaire behind one of [`others`]' ids.
fn load(id: &str) -> Option<Luminaire> {
    if let Some(template) = id.strip_prefix("tpl:") {
        return ALL_TEMPLATES
            .iter()
            .find(|t| t.id == template)
            .and_then(|t| template_luminaire(t));
    }
    let item = projects_ui::ctx()?.item(id.strip_prefix("item:")?)?;
    Luminaire::from_file(&item.name, item.content.as_bytes()).ok()
}

/// The Compare tab: "Luminaires | Sensors", and the comparison chosen.
pub fn compare_tab() -> AnyView {
    let locale = crate::i18n::use_locale();
    // luminaires or sensors (`cmpkind=sensors` in a link)
    let sensors_mode = use_context::<CompareRequests>()
        .map(|r| r.sensors_mode)
        .unwrap_or_else(|| RwSignal::new(link_wants_sensors()));
    let sensors_on = Memo::new(move |_| sensors_mode.get());

    // a link picks the first view (`#tab=compare&…&diagram=isocandela`)
    let mut model = Compare::default();
    let asked = use_context::<crate::components::app::RtLinkParams>().and_then(|p| {
        p.0.get_value()
            .iter()
            .find(|(k, _)| k == "diagram")
            .and_then(|(_, v)| Mode::from_id(v))
    });
    if let Some(mode) = asked {
        model.mode = mode;
    }
    let screen = fragment(model);
    // what the project offers to compare with
    Effect::new({
        let screen = screen.clone();
        move |_| {
            let offered = others();
            screen.update(move |m| {
                if m.others != offered {
                    m.others = offered;
                }
            });
        }
    });
    screen.on_effect(|effect| {
        if let ShellEffect::Intent { name, arg } = effect {
            if name == intent::PICK_OTHER {
                if let Some(other) = arg.get("id").and_then(|id| id.as_str()).and_then(load) {
                    super::app().set_other(Some(other));
                }
            }
        }
    });

    view! {
        <div class="compare-kind-toggle compare-diagram-toggle">
            <button class=move || if sensors_mode.get() { "" } else { "active" }
                on:click=move |_| sensors_mode.set(false)
            >{move || locale.get().ui.sensor_compare.mode_luminaires.clone()}</button>
            <button class=move || if sensors_mode.get() { "active" } else { "" }
                on:click=move |_| sensors_mode.set(true)
            >{move || format!("📡 {}", locale.get().ui.sensor_compare.mode_sensors)}</button>
        </div>
        // a memo: setting the mode to the value it has must not rebuild
        // the comparison (and lose its choices)
        {move || sensors_on.get().then(|| view! { <SensorCompare/> })}
        // (kept while the sensors are shown: its choices stay)
        <div class="compare-page" style:display=move || if sensors_mode.get() { "none" } else { "" }>
            {screen.view()}
        </div>
    }
    .into_any()
}
