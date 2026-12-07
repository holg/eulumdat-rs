//! Spectral weighting in the editor: the shared screen `weighting`
//! (eulumdat-app), shown below the Spectral tab's chooser. One source is the
//! app's luminaire; for "Compare sources" this host brings what only it
//! knows: the spectra of the current project (in the demo project: the
//! bundled templates that carry one), a place to keep a spectrum typed in
//! (the project), and the page's address for the link.

use eulumdat_app::screens::weighting::compare::{COPY_LINK, KEEP_SPECTRUM};
use eulumdat_app::screens::weighting::Weighting;
use eulumdat_app::ui::Effect as ShellEffect;
use eulumdat_app::weighting_compare::{
    spectrum_from_text, LibraryOrigin, LibrarySource, CUSTOM_MARK,
};
use eulumdat_spectrum::spd::Spd;
use leptos::prelude::*;

use super::fragment;
use crate::projects::{ItemKind, ProjectItem};
use crate::shell::file_handler;
use crate::shell::page::RtLinkParams;
use crate::shell::projects_ui;

/// The weighting keys of the start-up link (`weighting=…`, or `wcmp=1`
/// with the comparison's own), once per page load.
fn weighting_link() -> Vec<(String, String)> {
    use std::sync::atomic::{AtomicBool, Ordering};
    static APPLIED: AtomicBool = AtomicBool::new(false);
    if APPLIED.swap(true, Ordering::Relaxed) {
        return Vec::new();
    }
    use_context::<RtLinkParams>()
        .map(|p| p.0.get_value())
        .unwrap_or_default()
        .into_iter()
        .filter(|(key, _)| {
            matches!(
                key.as_str(),
                "weighting" | "wcmp" | "wcurve" | "wsrc" | "wbase" | "wbb" | "wcut"
            )
        })
        .collect()
}

/// The spectrum of a project item: the attached spectrum file, else the
/// item itself when it is a spectrum or an ATLA document with one.
fn item_spectrum(item: &ProjectItem) -> Option<Spd> {
    if let Some(att) = &item.spectrum {
        return spectrum_from_text(&att.name, &att.text);
    }
    spectrum_from_text(&item.name, &item.content)
}

/// Bundled templates with a spectrum: id, name, spectrum (read once).
fn template_spectra() -> Vec<(String, String, Spd)> {
    use crate::shell::templates::{TemplateFormat, ALL_TEMPLATES};
    thread_local! {
        static READ: std::cell::RefCell<Option<Vec<(String, String, Spd)>>> =
            const { std::cell::RefCell::new(None) };
    }
    READ.with(|read| {
        read.borrow_mut()
            .get_or_insert_with(|| {
                ALL_TEMPLATES
                    .iter()
                    .filter(|t| {
                        matches!(t.format, TemplateFormat::AtlaXml | TemplateFormat::AtlaJson)
                    })
                    .filter_map(|t| {
                        let content = eulumdat_wasm_templates::get_template_content(t.id)?;
                        let name = format!(
                            "{}.{}",
                            t.id,
                            if matches!(t.format, TemplateFormat::AtlaJson) {
                                "json"
                            } else {
                                "xml"
                            }
                        );
                        let spd = spectrum_from_text(&name, &content)?;
                        Some((t.id.to_string(), t.name.to_string(), spd))
                    })
                    .collect()
            })
            .clone()
    })
}

/// What a comparison can take by name here (tracked on the project): the
/// current project's luminaires, and the bundled templates, which the demo
/// project offers and a row of any project may name.
fn library() -> Vec<LibrarySource> {
    let projects = projects_ui::ctx();
    let demo = projects.is_none_or(|p| p.is_demo());
    let mut list: Vec<LibrarySource> = projects
        .and_then(|p| {
            p.with_current(|project| {
                project
                    .luminaires()
                    .map(|item| LibrarySource {
                        token: format!("item:{}", item.id),
                        name: item.name.clone(),
                        origin: if item.content.trim_start().starts_with(CUSTOM_MARK) {
                            LibraryOrigin::Custom
                        } else {
                            LibraryOrigin::Project
                        },
                        spd: item_spectrum(item),
                        offered: true,
                    })
                    .collect()
            })
        })
        .unwrap_or_default();
    list.extend(
        template_spectra()
            .into_iter()
            .map(|(id, name, spd)| LibrarySource {
                token: format!("tpl:{id}"),
                name,
                origin: LibraryOrigin::Template,
                spd: Some(spd),
                offered: demo,
            }),
    );
    list
}

thread_local! {
    /// The view as it was left (the chooser went to another view, the tab
    /// to another tab): shown again, it is as it was.
    static LEFT: std::cell::RefCell<Option<Weighting>> = const { std::cell::RefCell::new(None) };
}

/// Spectral weighting below the Spectral tab's chooser: one source, or
/// several side by side.
pub(super) fn weighting_part(set_tab: WriteSignal<crate::shell::page::Tab>) -> AnyView {
    let env = super::env_now();
    let link = weighting_link();
    // (a link's view first; else the one left earlier in this session)
    let left = LEFT.with(|left| left.borrow_mut().take());
    let mut model = match left {
        Some(left) if link.is_empty() => left.resumed(&env),
        _ => Weighting::page(&env, &link),
    };
    model.cmp.host_keeps = projects_ui::ctx().is_some();
    model.cmp.host_links = true;
    // (a link's comparison finds its sources at once)
    if model.shows_compare() {
        model.cmp.set_library(untrack(library));
    }
    let screen = fragment(model);
    let relink = super::follow_link(&screen);

    // the project's spectra, while the comparison is shown
    let compare = RwSignal::new(screen.model(|m| m.shows_compare()));
    screen.on_event({
        let screen = screen.clone();
        move || {
            let now = screen.model(|m| m.shows_compare());
            if compare.get_untracked() != now {
                compare.set(now);
            }
        }
    });
    Effect::new({
        let screen = screen.clone();
        move |_| {
            if !compare.get() {
                return;
            }
            let list = library();
            screen.update(move |m| m.cmp.set_library(list));
        }
    });
    screen.on_effect({
        let screen = screen.clone();
        move |effect| {
            // the weighting at the workplane of a room: the Interior
            // designer's tab (it takes the curve from the app's state)
            if let ShellEffect::Navigate { route, link } = effect {
                if let Some(tab) = super::tab_of_route(route, link) {
                    set_tab.set(tab);
                }
                return;
            }
            let ShellEffect::Intent { name, arg } = effect else {
                return;
            };
            match name.as_str() {
                // a spectrum typed in is a file of the project from now on
                KEEP_SPECTRUM => {
                    let (Some(key), Some(file), Some(text)) = (
                        arg.get("key").and_then(|v| v.as_u64()),
                        arg.get("name").and_then(|v| v.as_str()),
                        arg.get("text").and_then(|v| v.as_str()),
                    ) else {
                        return;
                    };
                    let Some(projects) = projects_ui::ctx() else {
                        return;
                    };
                    let id = projects.add_kept(file, text.to_string(), ItemKind::Luminaire);
                    let file = file.to_string();
                    screen.update(move |m| m.cmp.kept(key as u32, &id, &file));
                    // (the link names the project's file from now on)
                    relink();
                }
                // the address bar carries the comparison already
                COPY_LINK => {
                    let url = web_sys::window()
                        .and_then(|w| w.location().href().ok())
                        .unwrap_or_default();
                    file_handler::copy_text(url, |_| {});
                }
                _ => {}
            }
        }
    });
    on_cleanup({
        let screen = screen.clone();
        move || {
            let model = screen.model(|m| m.clone());
            LEFT.with(|left| *left.borrow_mut() = Some(model));
        }
    });
    view! { <div class="weighting-page">{screen.view()}</div> }.into_any()
}

#[cfg(test)]
mod tests {
    /// The vendor LED templates of the porphyrin demo carry their spectra,
    /// and the doses are the ones checked on the raw spectra (vendor-spectra
    /// test of the weighting fix: GY 0.256, Cree XE-G Amber 0.237, PC Amber
    /// 0.364).
    #[cfg(feature = "vendor-templates")]
    #[test]
    fn vendor_templates_carry_their_spectra() {
        use eulumdat_spectrum::observer::Observer;
        use eulumdat_spectrum::weighting::builtin_curve;
        use eulumdat_spectrum::weighting_compare::source_row_with;
        let t = super::template_spectra();
        let ppix = builtin_curve("ppix").unwrap();
        for (id, expected) in [
            ("ams-osram-gy-cs8pm1-23", 0.256),
            ("cree-xe-g-amber", 0.237),
            ("cree-xe-g-pc-amber", 0.364),
        ] {
            let (_, name, spd) = t
                .iter()
                .find(|(i, _, _)| i == id)
                .unwrap_or_else(|| panic!("{id}"));
            let row = source_row_with(spd, &ppix, Observer::V2).unwrap();
            eprintln!("{name}: {:.4} × A", row.ratio_to_a());
            assert!(
                (row.ratio_to_a() - expected).abs() < 0.0015,
                "{id}: {}",
                row.ratio_to_a()
            );
        }
    }

    /// The bundled templates that carry a spectrum are found (the demo LED
    /// among them).
    #[test]
    fn templates_with_a_spectrum() {
        let t = super::template_spectra();
        assert!(
            t.iter().any(|(id, _, _)| id == "demo-led-3000k"),
            "{}",
            t.len()
        );
    }
}
