//! Building blocks of the **Spectrum Lab** tab (luminaire SPD analysis).
//!
//! The Monte Carlo traces and the [`SpectralResult`] they produce are shared
//! code (`eulumdat_app::spectral`, also behind the Daylight & Sky screen);
//! the vendor-SPD presets and the card rendering of the Spectrum Lab live
//! here.

pub(crate) use eulumdat_app::spectral::{
    format_lux, format_photons, mel_hint, mesopic_hint, run_luminaire_trace, sp_hint,
    SpectralResult,
};
use eulumdat_goniosim::SourceSpectrum;
use leptos::prelude::*;

// ── Vendor SPD presets ───────────────────────────────────────────────────

/// Real measured vendor SPDs, embedded at compile time (feature
/// `vendor-spectra`: the files live in the repository's `docs/SPDs`, not in
/// the published crate, which shows the synthetic demo LED instead). Curated to tell the
/// spectral story: a warm/cool high-CRI LED pair (Luxeon 90-CRI), the Yuji WB
/// Day-vs-Nite pair (purpose-built for S/P demonstration), and a Signify lab
/// spectrum. Each is parsed on demand via `eulumdat::parse_spd`.
#[cfg(feature = "vendor-spectra")]
pub(crate) const PRESETS: &[(&str, &str)] = &[
    (
        "Yuji WB Nite 2200K (amber, low S/P)",
        include_str!("../../../../docs/SPDs/Youji-Nite/Yuji_WB_Nite_2200K.csv"),
    ),
    (
        "Yuji WB Nite 2700K",
        include_str!("../../../../docs/SPDs/Youji-Nite/Yuji_WB_Nite_2700K.csv"),
    ),
    (
        "Luxeon 90-CRI 3000K (warm LED)",
        include_str!("../../../../docs/SPDs/Luxeon_SPD_fixed/Luxeon_90_3000K.spd"),
    ),
    (
        "Luxeon 90-CRI 4000K (neutral LED)",
        include_str!("../../../../docs/SPDs/Luxeon_SPD_fixed/Luxeon_90_4000K.spd"),
    ),
    (
        "Yuji WB Day 5000K (daylight)",
        include_str!("../../../../docs/SPDs/Youji-Nite/Yuji_WB_Day_5000K.csv"),
    ),
    (
        "Luxeon 90-CRI 6500K (cool LED, high S/P)",
        include_str!("../../../../docs/SPDs/Luxeon_SPD_fixed/Luxeon_90_6500K.spd"),
    ),
    (
        "Signify tunable (retail 'bread')",
        include_str!("../../../../docs/SPDs/Signify/Signify bread .csv"),
    ),
];

/// Without the vendor spectra: our own synthetic white LED (3021 K).
#[cfg(not(feature = "vendor-spectra"))]
pub(crate) const PRESETS: &[(&str, &str)] = &[(
    "Demo LED 3000 K (synthetic)",
    include_str!("../../demo/demo_led_3000k.spd"),
)];

/// A source-spectrum preset — an index into [`PRESETS`].
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct SpdPreset(pub usize);

impl SpdPreset {
    pub(crate) fn label(&self) -> &'static str {
        PRESETS.get(self.0).map(|p| p.0).unwrap_or("SPD")
    }

    /// Parse the embedded vendor SPD into a `SourceSpectrum`. Falls back to a
    /// 3000 K synthetic spectrum if the file fails to parse.
    pub(crate) fn spectrum(&self) -> SourceSpectrum {
        match PRESETS.get(self.0) {
            Some((_, content)) => match eulumdat::parse_spd(content) {
                Ok(loaded) => SourceSpectrum::from_eulumdat(&loaded.spd),
                Err(_) => SourceSpectrum::from_cct(3000.0),
            },
            None => SourceSpectrum::from_cct(3000.0),
        }
    }

    pub(crate) fn index(&self) -> usize {
        self.0
    }
    pub(crate) fn from_index(i: usize) -> Self {
        SpdPreset(i.min(PRESETS.len().saturating_sub(1)))
    }

    /// Link id: the label up to its first "(", lower case, words joined
    /// by "-" ("Luxeon 90-CRI 4000K (neutral LED)" → `luxeon-90-cri-4000k`).
    /// Stable across builds, unlike the index (the preset list depends on
    /// the `vendor-spectra` feature).
    pub(crate) fn slug(&self) -> String {
        let label = self.label();
        let head = label.split('(').next().unwrap_or(label);
        head.split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(|w| w.to_ascii_lowercase())
            .collect::<Vec<_>>()
            .join("-")
    }

    /// The preset with this link id.
    pub(crate) fn from_slug(slug: &str) -> Option<Self> {
        (0..PRESETS.len()).map(SpdPreset).find(|p| p.slug() == slug)
    }
}

// ── Shared result rendering ──────────────────────────────────────────────

/// Render the metric cards + optional dark-sky report for a result. Shared by
/// both tabs. `show_dark_sky` gates the dark-sky report (luminaire-only);
/// `show_sky_card` prepends the sky-illuminance card (sky-only).
pub(crate) fn render_result(
    r: &SpectralResult,
    sl: &eulumdat_i18n::SpectrumLabLocale,
    road: f64,
) -> impl IntoView {
    let stats = sl
        .stats
        .replace("{photons}", &format_photons(r.photons))
        .replace("{pct}", &format!("{:.0}", r.detected_pct));

    let sky_card = if r.sky_mode {
        let regime = match r.regime {
            "day" => sl.regime_day.clone(),
            "twilight" => sl.regime_twilight.clone(),
            "moonlit" => sl.regime_moonlit.clone(),
            _ => sl.regime_night.clone(),
        };
        Some(metric_card(
            sl.sky_illuminance.clone(),
            format!("{} lx", format_lux(r.sky_lux)),
            format!("{regime} · {}: {:.1}°", sl.sun_altitude, r.sun_altitude),
            "#f0883e",
        ))
    } else {
        None
    };

    let r = r.clone();
    let sl = sl.clone();
    view! {
        <div>
            <div style="display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 12px; margin-bottom: 16px;">
                {sky_card}
                {metric_card(sl.cct.clone(), format!("{:.0} K", r.cct_k), format!("Duv {:+.4}", r.duv), "#58a6ff")}
                {metric_card(sl.sp_ratio.clone(), format!("{:.2}", r.sp_ratio), sp_hint(&sl, r.sp_ratio), "#a371f7")}
                {metric_card(sl.melanopic_der.clone(), format!("{:.2}", r.melanopic_der), mel_hint(&sl, r.melanopic_der), "#3fb950")}
                {metric_card(sl.mesopic_road.clone(), format!("{:.2} cd/m²", r.mesopic_road), mesopic_hint(&sl, r.mesopic_road, road), "#f0883e")}
            </div>

            {(!r.sky_mode).then(|| {
                let (meets, ulor, upward_cct, blue) = (r.meets_darksky, r.ulor, r.upward_cct, r.blue_pct);
                let sl2 = sl.clone();
                view! {
                <div style=format!(
                    "padding: 16px; border-radius: 8px; border: 1px solid {}; background: {};",
                    if meets { "rgba(63,185,80,0.4)" } else { "rgba(248,81,73,0.4)" },
                    if meets { "rgba(63,185,80,0.08)" } else { "rgba(248,81,73,0.08)" },
                )>
                    <div style="display: flex; align-items: center; gap: 8px; margin-bottom: 10px;">
                        <span style="font-size: 1.1rem;">{if meets { "✅" } else { "⚠️" }}</span>
                        <strong style="font-size: 1rem;">{sl2.dark_sky.clone()}</strong>
                        <span style=format!(
                            "margin-left: auto; font-size: 0.8rem; padding: 2px 10px; border-radius: 12px; background: {}; color: white;",
                            if meets { "#238636" } else { "#da3633" },
                        )>
                            {if meets { sl2.passes.clone() } else { sl2.fails.clone() }}
                        </span>
                    </div>
                    <div style="display: grid; grid-template-columns: repeat(auto-fit, minmax(140px, 1fr)); gap: 10px; font-size: 0.85rem;">
                        {report_row(sl2.ulor.clone(), format!("{ulor:.1}%"))}
                        {report_row(sl2.upward_cct.clone(), format!("{upward_cct:.0} K"))}
                        {report_row(sl2.blue_content.clone(), format!("{blue:.1}%"))}
                    </div>
                </div>
            }})}

            <div style="margin-top: 12px; font-size: 0.8rem; color: var(--text-muted, #8b949e); text-align: right;">
                {stats}
            </div>
        </div>
    }
}

// ── Card + hint helpers ──────────────────────────────────────────────────

pub(crate) fn metric_card(
    label: String,
    value: String,
    hint: String,
    accent: &str,
) -> impl IntoView {
    let border = format!("border-left: 3px solid {accent};");
    view! {
        <div style=format!("padding: 14px; background: var(--surface-elevated, #161b22); border: 1px solid var(--border, #30363d); border-radius: 8px; {border}")>
            <div style="font-size: 0.72rem; color: var(--text-muted, #8b949e); text-transform: uppercase; letter-spacing: 0.5px; margin-bottom: 6px;">{label}</div>
            <div style="font-size: 1.5rem; font-weight: 600; line-height: 1;">{value}</div>
            <div style="font-size: 0.78rem; color: var(--text-muted, #8b949e); margin-top: 4px;">{hint}</div>
        </div>
    }
}

pub(crate) fn report_row(label: String, value: String) -> impl IntoView {
    view! {
        <div>
            <div style="color: var(--text-muted, #8b949e); font-size: 0.72rem; text-transform: uppercase;">{label}</div>
            <div style="font-weight: 600;">{value}</div>
        </div>
    }
}

/// Yield control to the browser so the UI can repaint before a blocking trace.
pub(crate) async fn yield_to_browser() {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        let _ = web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 0);
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}
