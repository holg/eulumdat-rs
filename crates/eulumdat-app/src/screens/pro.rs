//! Candelabra Pro: what it holds and how to get it. Shown when a paid tool's
//! work is to be saved, exported or reported ([`crate::tier::gated`]) and as
//! a tool of its own while Pro is sold and not bought. The shell does the buying: intents [`intent::BUY`] and
//! [`intent::RESTORE`]; it tells the price and how the purchase goes with
//! the data event `pro` (`{price, busy, error, bought}`).

use serde_json::Value as Json;

use crate::tier;
use crate::ui::fmt::fill;
use crate::ui::{Cx, Effect, Env, LinkPairs, Screen, Tone, Ui};

/// The intents of the screen.
pub mod intent {
    /// Buy Pro.
    pub const BUY: &str = "buy_pro";
    /// Restore an earlier purchase.
    pub const RESTORE: &str = "restore_pro";
}

/// The Pro screen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pro {
    /// The tool whose save, export or report was asked for (shown again
    /// once Pro is bought, as it was left).
    pub from: String,
    /// A report was asked for (not a tool).
    pub report: bool,
    /// The shop's price, as it writes it ("49,99 €"); empty until told.
    pub price: String,
    /// A purchase or restore is under way.
    pub busy: bool,
    /// What the shop said went wrong.
    pub error: String,
    /// Bought (told by the shell, or the capability).
    pub bought: bool,
}

impl Pro {
    /// The tools of Pro as the catalogue names them (those this shell has).
    fn tools(env: &Env) -> Vec<(String, String)> {
        // (the catalogue of a shell with everything open: no locks, no Pro entry)
        super::catalog::catalog(env, false)
            .into_iter()
            .filter(|t| tier::is_pro(t.route))
            .map(|t| (format!("{} {}", t.icon, t.title), t.about))
            .collect()
    }
}

impl Screen for Pro {
    const ROUTE: &'static str = "pro";

    fn open(env: &Env, link: &LinkPairs) -> Self {
        let mut m = Self {
            bought: env.has(tier::CAP_PRO),
            ..Self::default()
        };
        for (key, value) in link {
            match key.as_str() {
                "from" => m.from = value.clone(),
                "report" => m.report = value == "1",
                _ => {}
            }
        }
        m
    }

    fn data(&mut self, name: &str, data: &Json, cx: &mut Cx<'_, Self>) {
        if name != "pro" {
            return;
        }
        if let Some(price) = data.get("price").and_then(Json::as_str) {
            self.price = price.to_string();
        }
        if let Some(busy) = data.get("busy").and_then(Json::as_bool) {
            self.busy = busy;
        }
        if let Some(error) = data.get("error").and_then(Json::as_str) {
            self.error = error.to_string();
        }
        if data.get("bought").and_then(Json::as_bool) == Some(true) {
            self.bought = true;
            self.busy = false;
            self.error.clear();
            // the tool that was asked for, now open
            if !self.from.is_empty() {
                cx.effect(Effect::Navigate {
                    route: self.from.clone(),
                    link: Vec::new(),
                });
            }
        }
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.ui.pro;
        ui.screen().title(format!("⭐ {}", t.title));
        let tools = Self::tools(env);
        if self.bought {
            ui.notice("bought", &t.bought).tone(Tone::Good);
        } else {
            if self.report {
                ui.notice("asked", &t.report_locked).tone(Tone::Accent);
            } else if let Some((name, _)) = super::catalog::catalog(env, false)
                .into_iter()
                .find(|c| c.route == self.from)
                .map(|c| (c.title, ()))
            {
                ui.notice("asked", fill(&t.tool_locked, &[("{tool}", name)]))
                    .tone(Tone::Accent);
            }
            ui.label(&t.intro).id("intro");
            ui.label(fill(
                &t.once,
                &[("{version}", tier::PRO_VERSION.to_string())],
            ))
            .id("once");
            if env.has(tier::CAP_NO_SHOP) {
                ui.notice("elsewhere", &t.elsewhere).hook("pro-elsewhere");
            } else {
                ui.row(|ui| {
                    let label = if self.price.is_empty() {
                        t.unlock.clone()
                    } else {
                        fill(&t.unlock_for, &[("{price}", self.price.clone())])
                    };
                    ui.button("buy", label)
                        .primary()
                        .enabled(!self.busy)
                        .hook("pro-buy")
                        .on_press(|m, cx| {
                            m.busy = true;
                            m.error.clear();
                            cx.intent(intent::BUY);
                        });
                    ui.button("restore", &t.restore)
                        .enabled(!self.busy)
                        .hook("pro-restore")
                        .on_press(|m, cx| {
                            m.busy = true;
                            m.error.clear();
                            cx.intent(intent::RESTORE);
                        });
                });
            }
            if self.busy {
                ui.hint(&t.busy).id("busy");
            }
            if !self.error.is_empty() {
                ui.notice("error", &self.error).tone(Tone::Error);
            }
        }
        ui.section("includes", &t.includes, |ui| {
            ui.label(&t.reports).id("reports");
            for (i, (title, about)) in tools.iter().enumerate() {
                ui.value(&format!("t{i}"), title, about);
            }
        })
        .fact("tools", tools.len());
        ui.hint(&t.free_stays).id("free");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{Session, UiEvent};

    fn selling() -> Env {
        Env::new("en").with_caps(&[tier::CAP_PAYWALL, "light_scene"])
    }

    #[test]
    fn buying_leads_back_to_the_tool() {
        // the tool itself is open; its save leads here
        let s = crate::screens::open("interior", selling(), &Vec::new()).expect("opens");
        assert_eq!(s.route(), "interior");
        drop(s);
        let mut s = Session::<Pro>::open(selling(), &vec![("from".into(), "interior".into())]);
        assert_eq!(s.model().from, "interior");
        s.dispatch(UiEvent::press("buy"));
        let effects = s.take_effects();
        assert!(
            effects
                .iter()
                .any(|e| matches!(e, Effect::Intent { name, .. } if name == intent::BUY)),
            "{effects:?}"
        );
        assert!(s.model().busy);
        s.dispatch(UiEvent::new(
            "",
            crate::ui::event::EventKind::Data {
                name: "pro".into(),
                data: serde_json::json!({ "price": "49,99 €", "bought": true }),
            },
        ));
        assert!(s.model().bought && !s.model().busy);
        let effects = s.take_effects();
        assert!(
            effects
                .iter()
                .any(|e| matches!(e, Effect::Navigate { route, .. } if route == "interior")),
            "{effects:?}"
        );
    }

    #[test]
    fn a_copy_that_cannot_sell_says_where_pro_is_sold() {
        for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
            let env = Env::new(lang).with_caps(&[tier::CAP_PAYWALL, tier::CAP_NO_SHOP]);
            let s = Session::<Pro>::open(env, &vec![("from".into(), "interior".into())]);
            assert!(s.table().problems().is_empty(), "{lang}");
            assert!(s.table().get("elsewhere").is_some(), "{lang}");
            assert!(s.table().get("buy").is_none(), "{lang}");
            assert!(s.table().get("restore").is_none(), "{lang}");
        }
        // the paid save stays locked there
        let save = Effect::SaveFile {
            name: "room.ifc".into(),
            resource: "x".into(),
            mime: String::new(),
        };
        assert!(tier::gated(true, "interior", &save).is_some());
    }

    #[test]
    fn free_tools_and_shells_without_a_shop_are_untouched() {
        // a free tool where Pro is sold
        let s = crate::screens::open("diagrams", selling(), &Vec::new()).expect("opens");
        assert_eq!(s.route(), "diagrams");
        // a Pro tool where nothing is sold
        let s = crate::screens::open("interior", Env::new("en"), &Vec::new()).expect("opens");
        assert_eq!(s.route(), "interior");
    }

    #[test]
    fn the_catalogue_marks_what_is_locked() {
        let tools = crate::screens::catalog::catalog(&selling(), false);
        let of = |route: &str| tools.iter().find(|t| t.route == route).expect(route);
        assert!(of("interior").locked && of("light-scene").locked);
        assert!(!of("diagrams").locked && !of("weighting").locked);
        assert!(tools.iter().any(|t| t.route == "pro"));
        let open = crate::screens::catalog::catalog(&Env::new("en"), false);
        assert!(open.iter().all(|t| !t.locked && t.route != "pro"));
        // every language says it
        for lang in ["de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
            let s =
                Session::<Pro>::open(Env::new(lang).with_caps(&[tier::CAP_PAYWALL]), &Vec::new());
            assert!(s.table().problems().is_empty(), "{lang}");
        }
    }
}
