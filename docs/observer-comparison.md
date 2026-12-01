# Photometric observer: 2° V(λ) and 10° V10(λ)

Candelabra calculates photometry with the CIE 2° standard observer V(λ),
as every lighting standard requires. A global setting, **Photometric
observer**, adds the CIE 10° supplementary observer V10(λ) for comparison.
Compliance checks (EN 12464-1 targets and uniformity, EN 13201, RP-8,
CJJ 45, EN 1838) always stay on the 2° observer.

The comparison at source, interior and road level follows the method of:

> Fryc I, Listowski M, Supronowicz R, Fryc J, Mozyrska D (2026).
> Installation-level quantification of the systematic difference in indoor
> LED lighting energy demand between the CIE 2° standard and CIE 10°
> supplementary photometric observers. *Scientific Reports*, article in
> press. <https://doi.org/10.1038/s41598-026-79196-5>
> Licence of the article: CC BY-NC-ND 4.0. Candelabra implements the method
> from its equations in its own code; no text, table or figure of the
> article is reproduced here or in the app.

## What is compared

The same radiation has two luminous fluxes, one per observer. Their
difference is a calculated difference between two weightings, not a
change of the light and not a statement about how bright it looks. The
app calls it that: "calculated difference", never a saving.

## Equations (numbered as in the paper)

- (1), (2) Luminous efficacy of radiation per observer, both integrals over
  380–780 nm:
  LER = K_m ∫Φe,λ V(λ) dλ / ∫Φe,λ dλ with K_m = 683.002 lm/W, and
  LER10 = K_m,10 ∫Φe,λ V10(λ) dλ / ∫Φe,λ dλ with K_m,10 = 683.601 lm/W.
- (3) δΦv = (1 − Φv/Φv,10) · 100 % = (1 − LER/LER10) · 100 %: how much lower
  the flux of the same spectrum is under the 2° observer.
- (4) AECLD = N · P · t / A (kWh·m⁻²·yr⁻¹): N luminaires of power P, annual
  operating time t, floor area A. The default t is 2250 h/yr (EN 15193-1).
- (5) The dimming alternative; with constant driver efficiency and constant
  LER10 (first-order approximation, as the paper states) the drive fraction
  is x = 1 − δΦv/100.
- (6) δΦv,net = (1 − R_ref / R_LED) · 100 %, with
- (7) R = LER10 / LER = Φv,10 / Φv, for the installed spectrum (R_LED) and for
  the reference source under which the target was established (R_ref).
  R_ref = 1 gives the gross δΦv; R_ref = R_LED gives 0.
- Mixed installations: δΦv,mix = Σ(Φv,j · δΦv,j) / Σ Φv,j over the
  luminaire types j.

Gross scenario: the numerical target is kept and checked with V10(λ).
Net scenario: the target is first converted with the reference source
(CIE illuminant A, or the CIE fluorescent illuminant FL1–FL12 nearest in
CCT). Gross and net are bounds; which one applies depends on how the target
was originally established.

## In the app

- **Setting** (header): CIE 2° standard observer (normative, default) or
  CIE 10° supplementary observer (not used for compliance). Link
  `observer=v10`. The ⓘ next to it links the paper. The registry is ready
  for the CIE 170-2:2015 cone-fundamental-based observers VF(λ) and
  VF,10(λ); they are not shipped yet.
- **What follows the setting**: dose per lux and per-lumen values in the
  spectral weighting view and its source comparison (LER column; the
  α-opic DER and the S/P ratio stay on V(λ), as their definitions require),
  and the illuminance shown next to the interior and road results.
- **Spectrum Lab**: LER, LER10, δΦv and R of the chosen spectrum, always
  both observers. The spectral comparison table has a δΦv column.
- **Interior designer → Observer comparison**: baseline AECLD of the
  design, then per scenario (gross, net) δΦv, the flux-equivalent count
  N · (1 − δΦv/100) (not a buildable layout), the smallest whole-luminaire
  layout that still reaches the target converted to V(λ) and the required
  U₀ (same layout routine and the same 30-cell point grid as the design),
  the dimming fraction and ΔAECLD. When the design itself stays below the
  required U₀, the layouts are held to the design's own U₀ and the panel
  says so (a design cannot be beaten on a value it does not reach itself).
  Optional section in the PDF report, with the citation as a footnote.
  Link keys of the Interior designer: `observer=v10`, `obsh` (hours),
  `obsref` (a / fl / none), `obsu0`, each written only when not the default.
- **Street designer → Observer comparison** (an extension beyond the
  published study: "Method of Fryc et al. 2026 applied to road lighting by
  Candelabra"): Ē and Emin of the design under both observers, luminaires
  per km, energy per km of road per year (t = 4000 h/yr by default,
  editable), gross and net δΦv, flux-equivalent luminaires per km, dimming
  fraction and ΔE per km. Road lighting is designed for photopic values in
  EN 13201; mesopic effects are not part of this comparison.
- **The luminaire's spectrum**: the attached or ATLA spectrum; an LDT / IES
  without one uses a spectrum synthesized from its colour temperature,
  marked "approximate". Without either, the panels say a spectrum is
  needed.

## Links to share

Each opens straight at the comparison, with the citation and DOI link of
the paper visible in the card or panel (relative to the site root, e.g.
`https://iesna.eu/` once deployed, `http://127.0.0.1:8042/` locally):

- Source level, a 4000 K white LED in Spectrum Lab:
  `app/#tab=spectrum-lab&spd=luxeon-90-cri-4000k`
  (`spd=` = the preset's label in lower case up to its first bracket).
- Installation level, the classroom at 500 lx with the panel open:
  `app/#interior?preset=2&sample=demo-led-3000k&sensor=none&obs=1`
  (add `observer=v10` to show the 10° illuminance next to the results).
- Road level, EN 13201 with the panel open (the Street designer loads
  without the extra click when a link names its tab):
  `app/#tab=street&sample=road-luminaire&standard=en13201&obs=1`
  (the road luminaire sample has no spectrum: the panel uses one
  synthesized from its 2000 K, marked approximate).

## Data

- V(λ): this crate's CIE 1931 ȳ(λ) table (= CIE 1924 V(λ)), 380–780 nm at
  5 nm (unchanged; existing results keep K_m = 683.0 lm/W, the comparison
  uses the two constants above).
- V10(λ): `crates/eulumdat-spectrum/data/observer/cie-1964-10deg-v10.txt`,
  every fifth value of the CIE dataset "CIE 1964 colour-matching functions,
  10 degree observer" (doi:10.25039/CIE.DS.sqksu2n5, CC BY-SA 4.0), so both
  observers are compared on the same 5 nm grid.
- Reference sources: CIE illuminant A from its formula; FL1–FL12 as their
  R values (`observer::FL_REFERENCES`), checked against the CIE spectra.

## Validation (tests)

`crates/eulumdat/tests/observer_comparison.rs`,
`crates/eulumdat-spectrum/src/observer.rs`,
`crates/eulumdat-spectrum/tests/weighting_presets.rs`:

| Check | Expected (paper) | Candelabra |
|---|---|---|
| δΦv, CIE illuminant A | 5.27 % ± 0.05 | 5.265 % |
| δΦv, FL11 | 5.39 % ± 0.05 | 5.395 % |
| δΦv, FL12 | 4.35 % ± 0.05 | 4.349 % |
| δΦv, FL7 | 8.40 % ± 0.05 | 8.397 % |
| FL1–FL12 range | 3.5–8.4 % | 3.53–8.40 % |
| δΦv from fluxes = from LERs | within 1e-9 | yes |
| Net with R_ref = 1 / R_ref = R_LED | gross / 0 | yes |
| Mix of 5 % and 9 % at equal flux | 7 % | 7 % |
| ΔAECLD, 13.8 kWh·m⁻²·yr⁻¹ at 7.06 % / 9.44 % | 0.97 / 1.30 | 0.974 / 1.303 |
| V(λ) results with the 2° setting | unchanged | bit-identical |
| V10 changes per-lux values, not the DER | — | yes |

Not validated against the paper: the class means of its LED databases
(the spectra are not shipped), the DIALux layouts of its three interiors,
the CIE LED-B illuminants (not in the repository), and anything about
perception (the paper's Tier 2, outside this calculation).
