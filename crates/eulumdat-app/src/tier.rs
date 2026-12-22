//! Free and Pro: every tool is free to use; taking the work out of the paid
//! tools (saving, exporting, sharing, PDF reports) is Pro.
//!
//! Pro is a one-time purchase per major version, not a subscription. A shell
//! that sells it declares the capability [`CAP_PAYWALL`] and, once bought,
//! [`CAP_PRO`]; a shell that declares neither (no shop yet) has everything
//! open, as before. The tools themselves always open; a shell passes what a
//! screen asks for through [`gated`], which turns a paid tool's save, share
//! or report into a visit to the Pro screen ([`crate::screens::pro`]).

use crate::ui::{Effect, Env};

/// A shell that sells Pro: its Pro tools are locked until bought.
pub const CAP_PAYWALL: &str = "paywall";
/// Pro is bought on this device (or restored).
pub const CAP_PRO: &str = "pro";
/// The shell shows what is Pro but cannot sell it (a copy of the app from
/// outside its store): declared with [`CAP_PAYWALL`], the Pro screen then
/// says where Pro is sold and offers no purchase.
pub const CAP_NO_SHOP: &str = "no_shop";

/// The major version a purchase is for.
pub const PRO_VERSION: u32 = 2;
/// The App Store's product (a non-consumable; a new one per major version).
pub const PRO_PRODUCT: &str = "eu.trahe.eulumdat.pro2";

/// The tools whose output is paid, by route: they work for everyone, saving
/// and exporting from them is Pro. From every other tool saving is free:
/// luminaire files (LDT, IES, TM-33; not GLDF, see [`is_gldf`]), diagrams, the Spectral tools with the
/// weighting (and its report), the Spectrum Lab.
pub const PRO_ROUTES: [&str; 19] = [
    // planning
    "interior",
    "outdoor",
    "street",
    // 3D and tracing
    "light-scene",
    "scene3d",
    "skyglow",
    "greenhouse",
    "goniometer",
    "daylight-sky",
    // data sheets and containers
    "chart-digitizer",
    "picture-colours",
    "gldf",
    "gldf-3d-panel",
    "l3d",
    // projects
    "projects",
    "project-editor",
    // (their own tools on some shells)
    "floor",
    "interior-plan",
    // building models: IFC opened, imported and exported (inside the
    // designers; this is the part by itself)
    "ifc-room",
];

/// The screens whose PDF report is free (every other report is Pro).
pub const FREE_REPORTS: [&str; 1] = ["weighting"];

/// A paid tool.
pub fn is_pro(route: &str) -> bool {
    PRO_ROUTES.contains(&route)
}

/// A GLDF container, by its file name: saving one is Pro from every tool.
pub fn is_gldf(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".gldf")
}

/// The shell sells Pro and it is not bought here.
pub fn selling(env: &Env) -> bool {
    env.has(CAP_PAYWALL) && !env.has(CAP_PRO)
}

/// Saving and exporting from this tool is locked here (the tool itself is
/// open). A shell marks such tools.
pub fn locked(env: &Env, route: &str) -> bool {
    is_pro(route) && selling(env)
}

/// A PDF report asked for by the screen `route` is locked here.
pub fn report_locked(env: &Env, route: &str) -> bool {
    selling(env) && !FREE_REPORTS.contains(&route)
}

/// What the shell does in place of `effect`, asked for by the screen `route`
/// where Pro is sold and not bought (`selling`): a paid tool's save or share
/// and every report but the free ones become a visit to the Pro screen;
/// `None` = the effect goes through as it is.
pub fn gated(selling: bool, route: &str, effect: &Effect) -> Option<Effect> {
    if !selling {
        return None;
    }
    let to_pro = |report: bool| {
        let mut link = vec![("from".to_string(), route.to_string())];
        link.push((
            if report { "report" } else { "save" }.to_string(),
            "1".to_string(),
        ));
        Some(Effect::Navigate {
            route: "pro".to_string(),
            link,
        })
    };
    match effect {
        Effect::Report { .. } if !FREE_REPORTS.contains(&route) => to_pro(true),
        Effect::SaveFile { .. } | Effect::Share { .. } if is_pro(route) => to_pro(false),
        // a GLDF container is Pro wherever it is saved from (the File menu too)
        Effect::SaveFile { name, .. } | Effect::Share { name, .. } if is_gldf(name) => {
            to_pro(false)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locked_only_where_pro_is_sold_and_not_bought() {
        let plain = Env::new("en");
        let selling = Env::new("en").with_caps(&[CAP_PAYWALL]);
        let bought = Env::new("en").with_caps(&[CAP_PAYWALL, CAP_PRO]);
        for route in PRO_ROUTES {
            assert!(!locked(&plain, route), "{route}");
            assert!(locked(&selling, route), "{route}");
            assert!(!locked(&bought, route), "{route}");
        }
        // what stays free
        for route in [
            "luminaire",
            "diagrams",
            "validation",
            "spectral",
            "weighting",
            "spectrum-lab",
            "quiz",
            "welcome",
            "overview",
        ] {
            assert!(!locked(&selling, route), "{route}");
        }
        assert!(report_locked(&selling, "diagrams"));
        assert!(!report_locked(&selling, "weighting"));
        assert!(!report_locked(&bought, "diagrams"));
        assert!(!report_locked(&plain, "diagrams"));
    }

    #[test]
    fn saving_from_a_paid_tool_goes_to_the_pro_screen() {
        let save = Effect::SaveFile {
            name: "room.ifc".into(),
            mime: "text/plain".into(),
            resource: "export/ifc".into(),
        };
        let to_pro =
            |e: Option<Effect>| matches!(e, Some(Effect::Navigate { route, .. }) if route == "pro");
        assert!(to_pro(gated(true, "interior", &save)));
        assert!(gated(false, "interior", &save).is_none());
        // a free tool saves
        assert!(gated(true, "app-bar", &save).is_none());
        assert!(gated(true, "diagrams", &save).is_none());
        // but never a GLDF container
        let gldf = Effect::SaveFile {
            name: "Road light.GLDF".into(),
            mime: "application/zip".into(),
            resource: "file_gldf".into(),
        };
        assert!(to_pro(gated(true, "app-bar", &gldf)));
        assert!(gated(false, "app-bar", &gldf).is_none());
        // navigation and the rest pass
        let go = Effect::Navigate {
            route: "diagrams".into(),
            link: Vec::new(),
        };
        assert!(gated(true, "interior", &go).is_none());
    }

    /// Every Pro route is a tool or screen of the app.
    #[test]
    fn pro_routes_exist() {
        for route in PRO_ROUTES {
            // (the container tools are there with the feature `gldf`)
            if !cfg!(feature = "gldf") && ["gldf", "gldf-3d-panel", "l3d"].contains(&route) {
                continue;
            }
            let known = crate::screens::ROUTES.contains(&route)
                || crate::screens::catalog::SHELL_ROUTES.contains(&route);
            assert!(known, "{route}");
        }
    }
}
