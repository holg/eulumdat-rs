//! The editor's Compare tab: luminaires are compared by the shared screen
//! `compare` (eulumdat-app), sensors by `sensor-compare`. What to compare
//! comes from the project (its luminaires and sensors; the bundled
//! templates and demo sensors in the Demo).

use eulumdat_app::app::CandelabraExt;
use eulumdat_app::app::Luminaire;
use eulumdat_app::screens::compare::{intent, Compare, Mode, Other};
use eulumdat_app::screens::sensor_compare::{intent as sensor_intent, SensorCompare};
use eulumdat_app::ui::Effect as ShellEffect;
use leptos::prelude::*;

use super::fragment;
use crate::projects::ItemKind;
use crate::shell::page::{OpenFiles, RtLinkParams};
use crate::shell::projects_ui::{self, EntrySource};
use crate::shell::sensor_view::{add_demo, SensorFiles};
use crate::shell::templates::{Template, TemplateFormat, ALL_TEMPLATES};

/// Requests to the Compare tab from the rest of the app (context, provided
/// by `App`): show the sensor mode, select a sensor that was just opened.
#[derive(Clone, Copy)]
pub struct CompareRequests {
    /// The Compare tab shows sensors instead of luminaires.
    pub sensors_mode: RwSignal<bool>,
    /// Name of a sensor to select (taken and cleared by the comparison).
    pub pick: RwSignal<Option<String>>,
    /// Both sensors to compare (A, B), e.g. from the dashboard.
    pub pair: RwSignal<Option<(String, String)>>,
}

/// A deep link asks for the sensor mode (`cmpkind=sensors`).
pub fn link_wants_sensors() -> bool {
    use_context::<RtLinkParams>()
        .map(|p| {
            p.0.get_value()
                .iter()
                .any(|(k, v)| k == "cmpkind" && v == "sensors")
        })
        .unwrap_or(false)
}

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

/// The sensors' comparison: the shared screen on the project's sensors
/// (its files go through the app's own opening, so a GLDF or a luminaire
/// among them is taken for what it is and joins the project).
fn sensor_compare(requests: Option<CompareRequests>) -> AnyView {
    let files = use_context::<SensorFiles>()
        .map(|f| f.0)
        .unwrap_or_else(|| RwSignal::new(Vec::new()));
    let open_files = use_context::<OpenFiles>();
    // a link's pair and conditions (`sa=demo0&sb=demo2&smount=3&sview=polar`)
    let link = use_context::<RtLinkParams>()
        .map(|p| p.0.get_value())
        .unwrap_or_default();
    let mut model = SensorCompare::from_link(&link);
    model.hosted = true;
    if model.wants_demo() {
        add_demo(files);
    }
    let screen = fragment(model);
    // the project's sensors
    Effect::new({
        let screen = screen.clone();
        move |_| {
            let listed = files.get();
            screen.update(move |m| {
                if m.sensors != listed {
                    m.sensors = listed;
                }
            });
        }
    });
    // asked from elsewhere: a pair (the dashboard), a sensor just opened
    if let Some(requests) = requests {
        Effect::new({
            let screen = screen.clone();
            move |_| {
                if let Some((a, b)) = requests.pair.get() {
                    requests.pair.set(None);
                    screen.update(move |m| m.pair(a, b));
                }
            }
        });
        Effect::new({
            let screen = screen.clone();
            move |_| {
                if let Some(name) = requests.pick.get() {
                    requests.pick.set(None);
                    screen.update(move |m| m.pick(name));
                }
            }
        });
    }
    screen.on_effect({
        let screen = screen.clone();
        move |effect| {
            let ShellEffect::Intent { name, arg } = effect else {
                return;
            };
            let text = |key: &str| arg.get(key).and_then(|v| v.as_str()).map(str::to_string);
            match name.as_str() {
                sensor_intent::LOAD_DEMO_SENSORS => add_demo(files),
                sensor_intent::OPEN_FILE => {
                    let file = text("token").and_then(|token| screen.take_file(&token));
                    if let (Some(open), Some(file)) = (open_files, file) {
                        open.open(vec![file]);
                    }
                }
                sensor_intent::COPY_LINK => {
                    if let (Some(hash), Some(window)) = (text("hash"), web_sys::window()) {
                        let at = window.location();
                        let url = format!(
                            "{}{}{hash}",
                            at.origin().unwrap_or_default(),
                            at.pathname().unwrap_or_default()
                        );
                        let _ = window.navigator().clipboard().write_text(&url);
                    }
                }
                _ => {}
            }
        }
    });
    view! { <div class="sensor-compare-page">{screen.view()}</div> }.into_any()
}

/// The Compare tab: "Luminaires | Sensors", and the comparison chosen.
pub fn compare_tab() -> AnyView {
    let locale = crate::i18n::use_locale();
    // luminaires or sensors (`cmpkind=sensors` in a link)
    let requests = use_context::<CompareRequests>();
    let sensors_mode = requests
        .map(|r| r.sensors_mode)
        .unwrap_or_else(|| RwSignal::new(link_wants_sensors()));
    let sensors_on = Memo::new(move |_| sensors_mode.get());

    // a link picks the first view (`#tab=compare&…&diagram=isocandela`)
    let mut model = Compare::default();
    let asked = use_context::<crate::shell::page::RtLinkParams>().and_then(|p| {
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
        {move || sensors_on.get().then(|| sensor_compare(requests))}
        // (kept while the sensors are shown: its choices stay)
        <div class="compare-page" style:display=move || if sensors_mode.get() { "none" } else { "" }>
            {screen.view()}
        </div>
    }
    .into_any()
}
