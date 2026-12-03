//! "Data" in the chart dialog: the luminaire data a datasheet PDF states,
//! read from its text by `eulumdat_digitize::datasheet` (deterministic: the
//! units and labels decide). Values are grouped by field; the best ranked
//! candidate of each field is chosen, a click on another chooses it and
//! shows where it stands on its page. The chosen values fill the light
//! distribution (name, manufacturer, flux, power, CCT, CRI, dimensions,
//! article) and the spectrum (name, manufacturer).

use crate::i18n::use_locale;
use eulumdat_digitize::chart::Rect;
use eulumdat_digitize::datasheet::{Fact, Field, INFO};
use leptos::prelude::*;
use std::collections::BTreeMap;

pub use eulumdat_app::ldc_chart::{chosen, default_choice, extras, field_name, LdtExtras};

/// The list of fields and their candidates, and the two "use" actions.
#[component]
pub fn DatasheetPanel(
    facts: Signal<Vec<Fact>>,
    choice: RwSignal<BTreeMap<Field, usize>>,
    /// Pages read.
    pages: Signal<usize>,
    /// Show a value where it stands: (page, box).
    on_show: Callback<(usize, Rect)>,
    on_use_ldc: Callback<()>,
    on_use_spectrum: Callback<()>,
) -> impl IntoView {
    let locale = use_locale();
    let muted = "color: var(--text-muted, #8b949e); font-size: 0.82rem;";
    move || {
        let t = locale.get().ui.digitize.clone();
        let all = facts.get();
        if all.is_empty() {
            return view! { <p class="chart-import-data-none" style=muted>{t.data_none.clone()}</p> }
                .into_any();
        }
        // fields in the extractor's order, each with its candidates
        let mut groups: Vec<(Field, Vec<usize>)> = Vec::new();
        for (i, f) in all.iter().enumerate() {
            match groups.last_mut() {
                Some((g, v)) if *g == f.field => v.push(i),
                _ => groups.push((f.field, vec![i])),
            }
        }
        let found = t
            .data_found
            .replace("{n}", &all.len().to_string())
            .replace("{pages}", &pages.get().to_string());
        let rows = groups
            .into_iter()
            .map(|(field, idx)| {
                let name = field_name(&t, field);
                let buttons = idx
                    .into_iter()
                    .map(|i| {
                        let f = all[i].clone();
                        let unit = field.unit();
                        let label = if unit.is_empty() {
                            f.value.text()
                        } else {
                            format!("{} {unit}", f.value.text())
                        };
                        let title = format!(
                            "{}{}« {} » · p. {}",
                            f.context,
                            if f.context.is_empty() { "" } else { " · " },
                            f.source,
                            f.page + 1
                        );
                        let context = (!f.context.is_empty() && f.context != INFO).then(|| f.context.clone());
                        let (page, rect, from_info) = (f.page, f.rect, f.context == INFO);
                        view! {
                            <button class="chart-import-data-value" data-field=field.key() data-value=f.value.text()
                                title=title
                                style=move || format!(
                                    "display: inline-flex; flex-direction: column; align-items: flex-start; padding: 2px 8px; border-radius: 5px; cursor: pointer; font-size: 0.82rem; text-align: left; background: var(--surface, transparent); color: var(--text, inherit); border: {};",
                                    if choice.get().get(&field) == Some(&i) { "2px solid var(--accent, #2563eb)" } else { "1px solid var(--border, #30363d)" })
                                on:click=move |_| {
                                    choice.update(|c| { c.insert(field, i); });
                                    if !from_info {
                                        on_show.run((page, rect));
                                    }
                                }>
                                <span style="font-weight: 600;">{label}</span>
                                {context.map(|c| view! { <span style="font-size: 0.72rem; opacity: 0.75;">{c}</span> })}
                            </button>
                        }
                    })
                    .collect_view();
                view! {
                    <div class="chart-import-data-field" data-field=field.key()
                        style="display: grid; grid-template-columns: 9.5em 1fr; gap: 6px; align-items: start; padding: 3px 0; border-bottom: 1px solid var(--border, #30363d);">
                        <span style="font-size: 0.85rem; padding-top: 3px;">{name}</span>
                        <div style="display: flex; gap: 4px; flex-wrap: wrap;">{buttons}</div>
                    </div>
                }
            })
            .collect_view();
        view! {
            <div class="chart-import-data" style="display: flex; flex-direction: column; gap: 6px;">
                <p style=format!("{muted} margin: 0;")>{t.data_hint.clone()}</p>
                <p class="chart-import-data-count" style=format!("{muted} margin: 0;")>{found}</p>
                <div style="max-height: 52vh; overflow-y: auto;">{rows}</div>
                <p style=format!("{muted} margin: 0;")>{t.data_note.clone()}</p>
                <div class="modal-actions" style="flex-wrap: wrap; justify-content: flex-start; gap: 6px;">
                    <button class="btn btn-primary chart-import-data-use-ldc" on:click=move |_| on_use_ldc.run(())>{t.data_use_ldc.clone()}</button>
                    <button class="btn btn-secondary chart-import-data-use-spectrum" on:click=move |_| on_use_spectrum.run(())>{t.data_use_spectrum.clone()}</button>
                </div>
            </div>
        }
        .into_any()
    }
}
