//! The project editor ("All projects" → ✎ Edit): one project's contents,
//! editable without opening them one by one.
//!
//! - Add files: luminaires and sensors go through the app's normal file
//!   handling (`app::OpenFiles`, after making this project the current one);
//!   spectra (.spd / .spdx / .csv) become spectrum items; datasheet PDFs and
//!   chart pictures become documents (`ItemKind::Document`).
//! - Luminaires: rename, open, remove; their spectrum: attach a file,
//!   digitize from a document of the project (or a new PDF / picture), digitize
//!   again from the recorded box and curve, remove, download as `.spdx`.
//! - Spectra: rename, open, attach to a luminaire, digitize again, `.spdx`.
//! - Documents: digitize a spectrum, download, rename, remove.
//! - Sensors and Light scenes: rename, open, remove.
//!
//! Digitizing uses the chart dialog (`spd_digitize`) with the project as its
//! target; the overview is hidden meanwhile and comes back when it closes.

use super::projects_ui::ctx;
use super::spd_digitize::{self, ChartImport, ChartKind, ChartTarget, Preset};
use crate::i18n::use_locale;
use crate::library::LibrarySource;
use crate::projects::{ItemKind, ProjectItem};
use leptos::prelude::*;

/// Open item `(project, item)` in the app (context, set up by `App`): the
/// project becomes the current one, the item opens like from the menu.
#[derive(Clone, Copy)]
pub struct OpenProjectItem(pub Callback<(String, String)>);

fn now() -> f64 {
    js_sys::Date::now()
}

/// A spectrum file's text as IES TM-27 `.spdx` (a `.spdx` stays as it is).
fn spdx_of(name: &str, text: &str) -> Option<String> {
    if text.contains("<IESTM2714") {
        return Some(text.to_string());
    }
    let loaded = eulumdat::parse_spd(text).ok()?;
    let mut doc = eulumdat::atla::LuminaireOpticalData::default();
    let stem = name.rsplit_once('.').map(|(s, _)| s).unwrap_or(name);
    doc.header.description = Some(stem.to_string());
    doc.header.document_creator = Some("Candelabra (candelabra.eu)".into());
    doc.emitters.push(eulumdat::atla::Emitter {
        spectral_distribution: Some(loaded.spd),
        ..Default::default()
    });
    let today = js_sys::Date::new_0()
        .to_iso_string()
        .as_string()
        .and_then(|s| s.get(..10).map(str::to_string));
    eulumdat::atla::spdx::write(&doc, 0, &eulumdat::atla::spdx::WriteOptions { today })
}

fn spdx_name(name: &str) -> String {
    let stem = name.rsplit_once('.').map(|(s, _)| s).unwrap_or(name);
    format!("{stem}.spdx")
}

fn is_spectrum_file(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.ends_with(".spd") || n.ends_with(".spdx") || n.ends_with(".csv")
}

fn size_text(bytes: usize) -> String {
    if bytes >= 1 << 20 {
        format!("{:.1} MB", bytes as f64 / (1 << 20) as f64)
    } else {
        format!("{:.0} kB", (bytes as f64 / 1024.0).max(1.0))
    }
}

/// The editor of project `project` (shown inside the overview).
#[component]
pub fn ProjectEditor(project: String) -> impl IntoView {
    let locale = use_locale();
    let Some(pc) = ctx() else {
        return ().into_any();
    };
    let ci = use_context::<ChartImport>();
    let open_item = use_context::<OpenProjectItem>();
    let open_files = use_context::<super::app::OpenFiles>();
    let pid = StoredValue::new(project);
    let confirm = RwSignal::new(None::<String>);
    let notice = RwSignal::new(None::<String>);
    let drag_over = RwSignal::new(false);
    let add_input: NodeRef<leptos::html::Input> = NodeRef::new();
    let attach_input: NodeRef<leptos::html::Input> = NodeRef::new();
    let new_doc_input: NodeRef<leptos::html::Input> = NodeRef::new();
    // the luminaire a file / a new document is for
    let attach_for = RwSignal::new(None::<String>);
    let doc_for = RwSignal::new(None::<String>);

    // the chart dialog on a document of this project: a spectrum (for a
    // luminaire) or a light distribution (a new luminaire)
    let open_chart = move |doc_id: String,
                           luminaire: Option<String>,
                           preset: Option<Preset>,
                           kind: ChartKind| {
        let Some(ci) = ci else { return };
        let Some(doc) = pc.project(&pid.get_value()).and_then(|p| {
            p.items
                .iter()
                .find(|i| i.id == doc_id && i.kind == ItemKind::Document)
                .cloned()
        }) else {
            return;
        };
        let Some(bytes) = doc.document_bytes() else {
            return;
        };
        ci.target.set(Some(ChartTarget {
            project: pid.get_value(),
            luminaire,
        }));
        ci.document.set(Some(doc_id));
        ci.preset.set(preset);
        ci.kind.set(kind);
        pc.close_overview();
        spd_digitize::start_bytes(doc.name.clone(), bytes, ci);
    };
    let digitize = move |doc_id: String, luminaire: Option<String>, preset: Option<Preset>| {
        open_chart(doc_id, luminaire, preset, ChartKind::Spectrum)
    };
    // "digitize again" for a spectrum text with a recorded document of this
    // project
    let again_of = move |text: &str| -> Option<(String, Preset)> {
        let (doc, preset) = spd_digitize::provenance(text)?;
        let doc = doc?;
        let here = pc
            .project(&pid.get_value())?
            .items
            .iter()
            .any(|i| i.id == doc && i.kind == ItemKind::Document);
        here.then_some((doc, preset))
    };
    let doc_name = move |text: &str| -> Option<String> {
        let (doc, _) = spd_digitize::provenance(text)?;
        let doc = doc?;
        pc.project(&pid.get_value())?
            .items
            .iter()
            .find(|i| i.id == doc)
            .map(|i| i.name.clone())
    };

    let add_files = move |files: Vec<web_sys::File>| {
        let project = pid.get_value();
        let mut others = Vec::new();
        let mut names = Vec::new();
        for file in files {
            let name = file.name();
            names.push(name.clone());
            if spd_digitize::is_chart_pdf(&name) || spd_digitize::is_chart_image(&name) {
                let project = project.clone();
                wasm_bindgen_futures::spawn_local(async move {
                    if let Ok(bytes) = gloo_file::futures::read_as_bytes(&file.into()).await {
                        if bytes.len() <= crate::projects::DOCUMENT_MAX_BYTES {
                            pc.add_to(&project, ProjectItem::document(&name, &bytes, now()));
                        }
                    }
                });
            } else if is_spectrum_file(&name) {
                let project = project.clone();
                wasm_bindgen_futures::spawn_local(async move {
                    if let Ok(text) = gloo_file::futures::read_as_text(&file.into()).await {
                        pc.add_to(
                            &project,
                            ProjectItem::new(
                                &name,
                                text,
                                ItemKind::Luminaire,
                                LibrarySource::LocalFile,
                                now(),
                            ),
                        );
                    }
                });
            } else {
                others.push(file);
            }
        }
        // luminaires, sensors, GLDF: the app's file handling, into this project
        if !others.is_empty() {
            if pc.current_id.get_untracked() != project {
                pc.switch(&project);
            }
            if let Some(of) = open_files {
                of.open(others);
            }
        }
        if !names.is_empty() {
            let t = locale.get_untracked().dashboard.project_editor;
            notice.set(Some(t.added.replace("{names}", &names.join(", "))));
        }
    };
    let files_of = |input: &web_sys::HtmlInputElement| -> Vec<web_sys::File> {
        input
            .files()
            .map(|l| (0..l.length()).filter_map(|i| l.get(i)).collect())
            .unwrap_or_default()
    };
    let on_add = move |ev: leptos::ev::Event| {
        let input: web_sys::HtmlInputElement = event_target(&ev);
        let files = files_of(&input);
        input.set_value("");
        add_files(files);
    };
    let on_attach = move |ev: leptos::ev::Event| {
        let input: web_sys::HtmlInputElement = event_target(&ev);
        let file = files_of(&input).into_iter().next();
        input.set_value("");
        let (Some(file), Some(lum)) = (file, attach_for.get_untracked()) else {
            return;
        };
        let name = file.name();
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(text) = gloo_file::futures::read_as_text(&file.into()).await {
                pc.attach_spectrum_to(&pid.get_value(), &lum, &name, &text);
            }
        });
    };
    let on_new_doc = move |ev: leptos::ev::Event| {
        let input: web_sys::HtmlInputElement = event_target(&ev);
        let file = files_of(&input).into_iter().next();
        input.set_value("");
        let Some(file) = file else { return };
        let lum = doc_for.get_untracked();
        let name = file.name();
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(bytes) = gloo_file::futures::read_as_bytes(&file.into()).await {
                let item = ProjectItem::document(&name, &bytes, now());
                let id = item.id.clone();
                pc.add_to(&pid.get_value(), item);
                digitize(id, lum, None);
            }
        });
    };
    let open = move |item: String| {
        if let Some(o) = open_item {
            o.0.run((pid.get_value(), item));
            pc.close_overview();
        }
    };
    let remove = move |item: String| {
        if confirm.get_untracked().as_deref() == Some(item.as_str()) {
            confirm.set(None);
            pc.remove_item(&pid.get_value(), &item);
        } else {
            confirm.set(Some(item));
        }
    };

    let cell = "padding: 5px 6px; vertical-align: top;";
    let muted = "color: var(--text-muted, #8b949e); font-size: 0.82rem;";

    // one name cell (rename in place)
    let name_cell = move |id: String, name: String| {
        view! {
            <td style=cell>
                <input type="text" class="project-item-name" prop:value=name style="min-width: 200px; width: 100%;"
                    on:change=move |ev| pc.rename_item(&pid.get_value(), &id, &event_target_value(&ev)) />
            </td>
        }
    };
    // the remove button (two clicks)
    let remove_btn = move |id: String, name: String| {
        let t = locale.get_untracked().dashboard.project_editor;
        let title = t.remove_title.clone();
        let (i1, i2, i3) = (id.clone(), id.clone(), id);
        view! {
            <button class=move || if confirm.get().as_deref() == Some(i1.as_str()) { "project-btn danger project-item-remove" } else { "project-btn project-item-remove" }
                title=title
                on:click=move |_| remove(i2.clone())>
                {move || if confirm.get().as_deref() == Some(i3.as_str()) { t.confirm_remove.replace("{name}", &name) } else { t.remove.clone() }}
            </button>
        }
    };

    view! {
        <div class="project-editor" data-project=pid.get_value()>
            {move || {
                let l = locale.get();
                let t = l.dashboard.project_editor.clone();
                let Some(p) = pc.with_project(&pid.get_value(), |p| p.clone()) else {
                    return view! { <p>{t.empty.clone()}</p> }.into_any();
                };
                let docs: Vec<(String, String)> = p.documents().map(|d| (d.id.clone(), d.name.clone())).collect();
                let lums: Vec<ProjectItem> = p.luminaires().filter(|i| !i.is_spectrum()).cloned().collect();
                let spectra: Vec<ProjectItem> = p.luminaires().filter(|i| i.is_spectrum()).cloned().collect();
                let lum_choices: Vec<(String, String)> = lums.iter().map(|i| (i.id.clone(), i.name.clone())).collect();
                let section = |title: String, n: usize| view! {
                    <h4 style="margin: 14px 0 4px;">{format!("{title} ({n})")}</h4>
                };
                view! {
                    <div style="display: flex; justify-content: space-between; align-items: center; gap: 12px; flex-wrap: wrap;">
                        <button class="project-btn project-editor-back" on:click=move |_| pc.editing.set(None)>{t.back.clone()}</button>
                        <input type="text" class="project-name project-editor-name" prop:value=p.name.clone() style="min-width: 260px; font-size: 1.05rem;"
                            on:change=move |ev| pc.rename_project(&pid.get_value(), &event_target_value(&ev)) />
                    </div>
                    {move || notice.get().map(|n| view! {
                        <p class="project-editor-notice" style="margin: 8px 0 0; padding: 6px 10px; border-radius: 6px; background: var(--bg-tertiary, rgba(127,127,127,0.12));">{n}</p>
                    })}
                    // add files
                    <div class="project-editor-drop"
                        style=move || format!("margin-top: 10px; padding: 12px; border: 2px dashed {}; border-radius: 8px; text-align: center;",
                            if drag_over.get() { "var(--primary-color, #2563eb)" } else { "var(--border, #30363d)" })
                        on:dragover=move |ev: leptos::ev::DragEvent| { ev.prevent_default(); drag_over.set(true); }
                        on:dragleave=move |_| drag_over.set(false)
                        on:drop=move |ev: leptos::ev::DragEvent| {
                            ev.prevent_default();
                            ev.stop_propagation();
                            drag_over.set(false);
                            if let Some(list) = ev.data_transfer().and_then(|d| d.files()) {
                                add_files((0..list.length()).filter_map(|i| list.get(i)).collect());
                            }
                        }>
                        <div style="font-weight: 600;">{t.add_title.clone()}</div>
                        <p style=format!("{muted} margin: 4px 0 8px;")>{t.add_hint.clone()}</p>
                        <button class="project-btn project-editor-add" on:click=move |_| { if let Some(i) = add_input.get_untracked() { i.click(); } }>{t.add_button.clone()}</button>
                    </div>
                    // luminaires
                    {section(t.luminaires.clone(), lums.len())}
                    {if lums.is_empty() { view! { <p style=muted>{t.empty.clone()}</p> }.into_any() } else {
                        let t = t.clone();
                        let docs = docs.clone();
                        view! {
                            <table class="project-editor-table project-editor-luminaires" style="width: 100%; border-collapse: collapse; font-size: 0.88rem;">
                                <thead><tr style="text-align: left; border-bottom: 1px solid var(--border, #30363d);">
                                    <th style=cell>{t.col_name.clone()}</th><th style=cell>{t.col_spectrum.clone()}</th><th></th>
                                </tr></thead>
                                <tbody>
                                    {lums.into_iter().map(|it| {
                                        let id = it.id.clone();
                                        let t = t.clone();
                                        let docs = docs.clone();
                                        let spectrum = it.spectrum.clone();
                                        let again = spectrum.as_ref().and_then(|s| again_of(&s.text));
                                        let from = spectrum.as_ref().and_then(|s| doc_name(&s.text));
                                        let (i_open, i_attach, i_sel, i_again, i_rm_sp, i_rm) =
                                            (id.clone(), id.clone(), id.clone(), id.clone(), id.clone(), id.clone());
                                        let sp_name = spectrum.as_ref().map(|s| s.name.clone());
                                        let sp_text = spectrum.as_ref().map(|s| (s.name.clone(), s.text.clone()));
                                        view! {
                                            <tr class="project-editor-row" data-kind="luminaire" data-id=id.clone() style="border-bottom: 1px solid var(--border, #30363d);">
                                                {name_cell(id.clone(), it.name.clone())}
                                                <td style=cell class="project-editor-spectrum" data-spectrum=sp_name.clone().unwrap_or_default()>
                                                    <div>{sp_name.clone().unwrap_or_else(|| t.no_spectrum.clone())}</div>
                                                    {from.map(|d| view! { <div style=muted>{t.digitized_from.replace("{doc}", &d)}</div> })}
                                                </td>
                                                <td style=format!("{cell} display: flex; gap: 4px; flex-wrap: wrap;")>
                                                    <button class="project-btn" on:click=move |_| open(i_open.clone())>{t.open.clone()}</button>
                                                    <button class="project-btn project-attach-file" on:click=move |_| {
                                                        attach_for.set(Some(i_attach.clone()));
                                                        if let Some(i) = attach_input.get_untracked() { i.click(); }
                                                    }>{t.attach_file.clone()}</button>
                                                    <select class="project-btn project-digitize-from" on:change=move |ev| {
                                                        let v = event_target_value(&ev);
                                                        // a menu, not a setting: back to its title
                                                        event_target::<web_sys::HtmlSelectElement>(&ev).set_value("");
                                                        if v == "new" {
                                                            doc_for.set(Some(i_sel.clone()));
                                                            if let Some(i) = new_doc_input.get_untracked() { i.click(); }
                                                        } else if !v.is_empty() {
                                                            digitize(v, Some(i_sel.clone()), None);
                                                        }
                                                    }>
                                                        <option value="" selected=true>{t.from_document.clone()}</option>
                                                        {docs.iter().map(|(d, n)| view! { <option value=d.clone()>{n.clone()}</option> }).collect_view()}
                                                        <option value="new">{t.from_new.clone()}</option>
                                                    </select>
                                                    {again.map(|(doc, preset)| view! {
                                                        <button class="project-btn project-digitize-again" on:click=move |_| digitize(doc.clone(), Some(i_again.clone()), Some(preset.clone()))>{t.digitize_again.clone()}</button>
                                                    })}
                                                    {sp_text.map(|(n, txt)| {
                                                        let t2 = t.clone();
                                                        view! {
                                                            <button class="project-btn project-spdx" on:click=move |_| {
                                                                if let Some(x) = spdx_of(&n, &txt) {
                                                                    super::file_handler::download_file(&spdx_name(&n), &x, "application/xml");
                                                                }
                                                            }>{t2.download_spdx.clone()}</button>
                                                            <button class="project-btn project-remove-spectrum" on:click={
                                                                let i = i_rm_sp.clone();
                                                                move |_| pc.detach_spectrum(&pid.get_value(), &i)
                                                            }>{t2.remove_spectrum.clone()}</button>
                                                        }
                                                    })}
                                                    {remove_btn(i_rm, it.name.clone())}
                                                </td>
                                            </tr>
                                        }
                                    }).collect_view()}
                                </tbody>
                            </table>
                        }.into_any()
                    }}
                    // spectra
                    {section(t.spectra.clone(), spectra.len())}
                    {if spectra.is_empty() { view! { <p style=muted>{t.empty.clone()}</p> }.into_any() } else {
                        let t = t.clone();
                        view! {
                            <table class="project-editor-table project-editor-spectra" style="width: 100%; border-collapse: collapse; font-size: 0.88rem;">
                                <tbody>
                                    {spectra.into_iter().map(|it| {
                                        let id = it.id.clone();
                                        let t = t.clone();
                                        let again = again_of(&it.content);
                                        let from = doc_name(&it.content);
                                        let lum_choices = lum_choices.clone();
                                        let (name, text) = (it.name.clone(), it.content.clone());
                                        let (i_open, i_rm) = (id.clone(), id.clone());
                                        let (n2, txt2) = (name.clone(), text.clone());
                                        view! {
                                            <tr class="project-editor-row" data-kind="spectrum" data-id=id.clone() style="border-bottom: 1px solid var(--border, #30363d);">
                                                {name_cell(id.clone(), it.name.clone())}
                                                <td style=format!("{cell} {muted}")>{from.map(|d| t.digitized_from.replace("{doc}", &d))}</td>
                                                <td style=format!("{cell} display: flex; gap: 4px; flex-wrap: wrap;")>
                                                    <button class="project-btn" on:click=move |_| open(i_open.clone())>{t.open.clone()}</button>
                                                    {(!lum_choices.is_empty()).then(|| view! {
                                                        <select class="project-btn project-attach-to" on:change=move |ev| {
                                                            let v = event_target_value(&ev);
                                                            event_target::<web_sys::HtmlSelectElement>(&ev).set_value("");
                                                            if !v.is_empty() {
                                                                pc.attach_spectrum_to(&pid.get_value(), &v, &name, &text);
                                                            }
                                                        }>
                                                            <option value="" selected=true>{t.attach_to.clone()}</option>
                                                            {lum_choices.iter().map(|(i, n)| view! { <option value=i.clone()>{n.clone()}</option> }).collect_view()}
                                                        </select>
                                                    })}
                                                    {again.map(|(doc, preset)| view! {
                                                        <button class="project-btn project-digitize-again" on:click=move |_| digitize(doc.clone(), None, Some(preset.clone()))>{t.digitize_again.clone()}</button>
                                                    })}
                                                    <button class="project-btn project-spdx" on:click=move |_| {
                                                        if let Some(x) = spdx_of(&n2, &txt2) {
                                                            super::file_handler::download_file(&spdx_name(&n2), &x, "application/xml");
                                                        }
                                                    }>{t.download_spdx.clone()}</button>
                                                    {remove_btn(i_rm, it.name.clone())}
                                                </td>
                                            </tr>
                                        }
                                    }).collect_view()}
                                </tbody>
                            </table>
                        }.into_any()
                    }}
                    // documents
                    {section(t.documents.clone(), docs.len())}
                    {if docs.is_empty() { view! { <p style=muted>{t.empty.clone()}</p> }.into_any() } else {
                        let t = t.clone();
                        view! {
                            <table class="project-editor-table project-editor-documents" style="width: 100%; border-collapse: collapse; font-size: 0.88rem;">
                                <tbody>
                                    {p.documents().cloned().collect::<Vec<_>>().into_iter().map(|it| {
                                        let id = it.id.clone();
                                        let t = t.clone();
                                        let kind = if spd_digitize::is_chart_pdf(&it.name) { t.kind_pdf.clone() } else { t.kind_picture.clone() };
                                        let details = format!("{kind}, {}", size_text(it.document_size()));
                                        let (i_dig, i_ldc, i_rm) = (id.clone(), id.clone(), id.clone());
                                        let item = it.clone();
                                        view! {
                                            <tr class="project-editor-row" data-kind="document" data-id=id.clone() style="border-bottom: 1px solid var(--border, #30363d);">
                                                {name_cell(id.clone(), it.name.clone())}
                                                <td style=format!("{cell} {muted}")>{details}</td>
                                                <td style=format!("{cell} display: flex; gap: 4px; flex-wrap: wrap;")>
                                                    <button class="project-btn project-digitize" on:click=move |_| digitize(i_dig.clone(), None, None)>{t.digitize.clone()}</button>
                                                    <button class="project-btn project-digitize-ldc" on:click=move |_| open_chart(i_ldc.clone(), None, None, ChartKind::Light)>{t.digitize_ldc.clone()}</button>
                                                    <button class="project-btn project-download" on:click=move |_| {
                                                        if let Some(b) = item.document_bytes() {
                                                            let mime = if spd_digitize::is_chart_pdf(&item.name) { "application/pdf" } else { "application/octet-stream" };
                                                            super::file_handler::download_bytes(&item.name, &b, mime);
                                                        }
                                                    }>{t.download.clone()}</button>
                                                    {remove_btn(i_rm, it.name.clone())}
                                                </td>
                                            </tr>
                                        }
                                    }).collect_view()}
                                </tbody>
                            </table>
                        }.into_any()
                    }}
                    <p style=format!("{muted} margin: 4px 0 0;")>{t.doc_note.clone()}</p>
                    // sensors, scenes, floors
                    {[(t.sensors.clone(), ItemKind::Sensor), (t.scenes.clone(), ItemKind::Scene), (t.floors.clone(), ItemKind::Floor)].into_iter().map(|(title, kind)| {
                        let items: Vec<ProjectItem> = p.items.iter().filter(|i| i.kind == kind).cloned().collect();
                        let t = t.clone();
                        view! {
                            {section(title, items.len())}
                            {if items.is_empty() { view! { <p style=muted>{t.empty.clone()}</p> }.into_any() } else {
                                view! {
                                    <table class="project-editor-table" style="width: 100%; border-collapse: collapse; font-size: 0.88rem;">
                                        <tbody>
                                            {items.into_iter().map(|it| {
                                                let id = it.id.clone();
                                                let (i_open, i_rm) = (id.clone(), id.clone());
                                                let t = t.clone();
                                                view! {
                                                    <tr class="project-editor-row" data-kind=format!("{kind:?}").to_lowercase() data-id=id.clone() style="border-bottom: 1px solid var(--border, #30363d);">
                                                        {name_cell(id.clone(), it.name.clone())}
                                                        <td style=format!("{cell} display: flex; gap: 4px;")>
                                                            <button class="project-btn" on:click=move |_| open(i_open.clone())>{t.open.clone()}</button>
                                                            {remove_btn(i_rm, it.name.clone())}
                                                        </td>
                                                    </tr>
                                                }
                                            }).collect_view()}
                                        </tbody>
                                    </table>
                                }.into_any()
                            }}
                        }
                    }).collect_view()}
                }.into_any()
            }}
            <input node_ref=add_input type="file" multiple=true style="display: none;" class="project-editor-file" on:change=on_add />
            <input node_ref=attach_input type="file" style="display: none;" class="project-editor-attach-file"
                accept=".spd,.SPD,.spdx,.SPDX,.csv,.CSV,.txt,.TXT" on:change=on_attach />
            <input node_ref=new_doc_input type="file" style="display: none;" class="project-editor-new-doc"
                accept=".pdf,.PDF,.png,.PNG,.jpg,.JPG,.jpeg,.JPEG,.webp,.WEBP,application/pdf,image/*" on:change=on_new_doc />
        </div>
    }
    .into_any()
}
