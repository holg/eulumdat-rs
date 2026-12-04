//! The channel mixer of the TM-25 panel: the blue and yellow ray files a
//! vendor ships per white LED (ams OSRAM) combined into one TM-25 file with
//! the flux split of a colour bin, or the split solved for a target CCT;
//! the mix is opened in the viewer or saved. The mixing is `tm25ray::mix`;
//! the colour comes from `eulumdat_spectrum::colorimetry`. (Moved from the
//! web's TM-25 page.)
//!
//! Each file is reduced to a flux-preserving reservoir of up to
//! [`KEEP_PER_CHANNEL`] rays (read beside the UI, as a job), so files of
//! 100 000 to a million rays are the intended inputs.

use std::sync::Arc;

use eulumdat_tm25::{
    mix, mixed_spectrum, mixed_totals, to_bytes, weights_for_flux_fractions, Channel, Header,
    MixMode, Ray, Reservoir, SpectralTable, Tm25Reader,
};

/// Rays kept per channel (flux rescaled to the file's total).
pub const KEEP_PER_CHANNEL: usize = 300_000;

/// One channel file, read.
pub struct Loaded {
    pub name: String,
    /// What it is called in the mix ("blue", "yellow" …: from its name).
    pub label: String,
    pub header: Header,
    pub rays: Vec<Ray>,
    /// A bin's spectrum in place of the file's table, with its file name.
    pub spectrum: Option<(String, SpectralTable)>,
}

impl Loaded {
    pub fn lumens(&self) -> f64 {
        self.rays
            .iter()
            .map(|r| f64::from(r.luminous_flux_lm.unwrap_or(0.0)))
            .sum()
    }

    pub fn watts(&self) -> f64 {
        self.rays
            .iter()
            .map(|r| f64::from(r.radiant_flux_w.unwrap_or(0.0)))
            .sum()
    }

    /// The flux the shares are of: lumens, or watts for a radiometric file.
    pub fn flux(&self) -> f64 {
        let lm = self.lumens();
        if lm > 0.0 {
            lm
        } else {
            self.watts()
        }
    }
}

/// A channel of the mixer (the same file is the same channel: compared by
/// what it points to, never ray by ray).
#[derive(Clone)]
pub struct MixChannel(pub Arc<Loaded>);

impl PartialEq for MixChannel {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for MixChannel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MixChannel")
            .field("name", &self.0.name)
            .field("rays", &self.0.rays.len())
            .finish()
    }
}

/// The name's colour word, else its start.
pub fn colour_label(name: &str) -> String {
    const COLOURS: [&str; 10] = [
        "blue", "yellow", "red", "green", "amber", "white", "cyan", "lime", "phosphor", "uv",
    ];
    name.split(['_', '-', ' ', '.'])
        .find(|t| COLOURS.contains(&t.to_lowercase().as_str()))
        .map(str::to_lowercase)
        .unwrap_or_else(|| name.chars().take(12).collect())
}

/// A channel file read into a reservoir of rays.
pub fn load_channel(name: &str, bytes: Vec<u8>) -> Result<Loaded, String> {
    let mut reader = Tm25Reader::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let header = reader.header().clone();
    let mut res = Reservoir::new(KEEP_PER_CHANNEL, 1);
    loop {
        let chunk = reader.read_chunk(65_536).map_err(|e| e.to_string())?;
        if chunk.is_empty() {
            break;
        }
        for r in chunk {
            res.push(r);
        }
    }
    let rays = res.finish();
    if rays.is_empty() {
        return Err(String::new());
    }
    Ok(Loaded {
        label: colour_label(name),
        name: name.to_string(),
        header,
        rays,
        spectrum: None,
    })
}

/// `nm value` lines, as the vendors' spectrum `.txt` files are.
pub fn parse_spectrum_txt(text: &str) -> Option<SpectralTable> {
    let mut t = SpectralTable::default();
    for line in text.lines() {
        let mut it = line.split(['\t', ' ', ';', ',']).filter(|s| !s.is_empty());
        if let (Some(a), Some(b)) = (it.next(), it.next()) {
            if let (Ok(nm), Ok(v)) = (a.parse::<f32>(), b.parse::<f32>()) {
                t.wavelengths_nm.push(nm);
                t.values.push(v);
            }
        }
    }
    (t.len() >= 2).then_some(t)
}

/// The channels with weights from flux shares (luminous, or radiant for
/// radiometric files; normalised).
fn with_weights<'a>(loaded: &'a [MixChannel], fractions: &[f64]) -> Vec<Channel<'a>> {
    let lm: Vec<f64> = loaded.iter().map(|l| l.0.flux().max(1e-12)).collect();
    let fr: Vec<f64> = (0..loaded.len())
        .map(|i| fractions.get(i).copied().unwrap_or(0.0).max(0.0))
        .collect();
    let w = weights_for_flux_fractions(&lm, &fr);
    loaded
        .iter()
        .zip(w)
        .map(|(l, weight)| Channel {
            header: &l.0.header,
            rays: &l.0.rays,
            weight,
            label: l.0.label.clone(),
            spectrum: l.0.spectrum.as_ref().map(|(_, t)| t.clone()),
        })
        .collect()
}

/// The mix's colour: CCT (K), Duv, x, y; none without a spectrum the
/// channels share.
pub fn colour_of(loaded: &[MixChannel], fractions: &[f64]) -> Option<(f64, f64, f64, f64)> {
    let ch = with_weights(loaded, fractions);
    let t = mixed_spectrum(&ch)?;
    let spd = eulumdat_spectrum::Spd::new(
        &t.wavelengths_nm
            .iter()
            .map(|w| f64::from(*w))
            .collect::<Vec<_>>(),
        &t.values.iter().map(|v| f64::from(*v)).collect::<Vec<_>>(),
    );
    let c = eulumdat_spectrum::colorimetry::analyze(&spd);
    Some((c.cct_k, c.duv, c.x, c.y))
}

/// What the mix comes to: its colour, lumens and watts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Preview {
    pub colour: Option<(f64, f64, f64, f64)>,
    pub lumens: f64,
    pub watts: f64,
}

pub fn preview(loaded: &[MixChannel], fractions: &[f64]) -> Preview {
    let ch = with_weights(loaded, fractions);
    let (lumens, watts) = mixed_totals(&ch);
    Preview {
        colour: colour_of(loaded, fractions),
        lumens,
        watts,
    }
}

/// Why a split cannot be solved.
#[derive(Clone, Debug, PartialEq)]
pub enum SolveError {
    /// The solver works with exactly two channels.
    NotTwo,
    /// The target is outside what the two can mix (lowest, highest CCT).
    Outside(f64, f64),
}

/// The first channel's share of the luminous flux that gives `target` K
/// (two channels; the CCT rises with the first's share: blue first).
pub fn solve_split(loaded: &[MixChannel], target: f64) -> Result<f64, SolveError> {
    if loaded.len() != 2 {
        return Err(SolveError::NotTwo);
    }
    let cct = |f: f64| colour_of(loaded, &[f, 1.0 - f]).map_or(0.0, |c| c.0);
    let (mut lo, mut hi) = (0.002f64, 0.6f64);
    if !(cct(lo) < target && target < cct(hi)) {
        return Err(SolveError::Outside(cct(lo), cct(hi)));
    }
    for _ in 0..40 {
        let mid = 0.5 * (lo + hi);
        if cct(mid) < target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Ok(0.5 * (lo + hi))
}

/// The mix's file name (after the first channel's).
pub fn mix_name(loaded: &[MixChannel]) -> String {
    let Some(first) = loaded.first() else {
        return "mix.TM25RAY".into();
    };
    let stem = first
        .0
        .name
        .split("_IES_TM25")
        .next()
        .unwrap_or(&first.0.name)
        .trim_end_matches(".TM25RAY")
        .trim_end_matches(".tm25ray")
        .to_string();
    format!("{stem}_mix.TM25RAY")
}

/// The mix as a TM-25 file: its name and bytes. `indexed`: the channel
/// spectra kept as tables (TM-25 identifier 4, radiometric).
pub fn build(
    loaded: &[MixChannel],
    fractions: &[f64],
    indexed: bool,
) -> Result<(String, Vec<u8>), String> {
    if loaded.is_empty() {
        return Err(String::new());
    }
    let ch = with_weights(loaded, fractions);
    let mode = if indexed {
        MixMode::Indexed
    } else {
        MixMode::Shared
    };
    let (h, rays) = mix(&ch, mode).map_err(|e| e.to_string())?;
    let bytes = to_bytes(&h, &rays).map_err(|e| e.to_string())?;
    Ok((mix_name(loaded), bytes))
}

/// The mixer's state in the panel.
#[derive(Clone, Debug, PartialEq)]
pub struct Mixer {
    /// The section is open.
    pub open: bool,
    pub channels: Vec<MixChannel>,
    /// Each channel's share of the luminous flux (0 … 1).
    pub fractions: Vec<f64>,
    pub indexed: bool,
    pub target_cct: f64,
    /// Files being read.
    pub reading: Vec<String>,
    /// A message (a file that could not be read, a split not solved).
    pub message: String,
    /// What the mix comes to (made in `derive`, by `preview_key`).
    pub preview: Option<Preview>,
    pub preview_key: u64,
}

impl Default for Mixer {
    fn default() -> Self {
        Self {
            open: false,
            channels: Vec::new(),
            fractions: Vec::new(),
            indexed: false,
            target_cct: 3000.0,
            reading: Vec::new(),
            message: String::new(),
            preview: None,
            preview_key: 0,
        }
    }
}

impl Mixer {
    /// The shares the files have themselves (weights of 1).
    pub fn own_split(&mut self) {
        let total: f64 = self
            .channels
            .iter()
            .map(|c| c.0.flux())
            .sum::<f64>()
            .max(1e-12);
        self.fractions = self.channels.iter().map(|c| c.0.flux() / total).collect();
    }

    /// What the mix depends on.
    pub fn key(&self) -> u64 {
        let ptrs: Vec<usize> = self
            .channels
            .iter()
            .map(|c| Arc::as_ptr(&c.0) as usize)
            .collect();
        let fractions: Vec<u64> = self.fractions.iter().map(|f| f.to_bits()).collect();
        crate::ui::key_of(&(ptrs, fractions, self.indexed))
    }

    /// The preview for the current channels and shares.
    pub fn refresh(&mut self) {
        let key = self.key();
        if key == self.preview_key {
            return;
        }
        self.preview_key = key;
        self.preview = (self.channels.len() >= 2).then(|| preview(&self.channels, &self.fractions));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A channel of `n` rays of one wavelength region (a spectrum table of
    /// a narrow band at `nm`).
    fn channel(name: &str, nm: f32, lumens_per_ray: f32, n: usize) -> MixChannel {
        let mut header = Header::new(eulumdat_tm25::KnownDataFlags {
            position: true,
            direction: true,
            luminous_flux: true,
            ..Default::default()
        });
        let mut t = SpectralTable::default();
        for w in (380..=780).step_by(5) {
            t.wavelengths_nm.push(w as f32);
            let d = (w as f32 - nm) / 25.0;
            t.values.push((-d * d).exp());
        }
        header.spectral_id = eulumdat_tm25::SpectralId::SharedTable;
        header.spectra = vec![t];
        header.luminous_flux_lm = lumens_per_ray * n as f32;
        let rays = (0..n)
            .map(|i| Ray {
                x: i as f32 * 0.001,
                kz: 1.0,
                luminous_flux_lm: Some(lumens_per_ray),
                ..Ray::default()
            })
            .collect();
        MixChannel(Arc::new(Loaded {
            name: name.into(),
            label: colour_label(name),
            header,
            rays,
            spectrum: None,
        }))
    }

    #[test]
    fn names_and_spectra() {
        assert_eq!(colour_label("LED_blue_IES_TM25.TM25RAY"), "blue");
        assert_eq!(colour_label("Yellow-phosphor.TM25RAY"), "yellow");
        assert_eq!(colour_label("abcdefghijklmnop"), "abcdefghijkl");
        // (tabs, semicolons, commas or spaces between; a header line skipped)
        let t = parse_spectrum_txt("nm\tvalue\n400\t0.1\n500;1\n600 0.5\n").unwrap();
        assert_eq!(t.wavelengths_nm, vec![400.0, 500.0, 600.0]);
        assert_eq!(t.values, vec![0.1, 1.0, 0.5]);
        assert!(parse_spectrum_txt("only text").is_none());
    }

    #[test]
    fn the_split_follows_the_files_and_mixes() {
        let mut m = Mixer {
            channels: vec![
                channel("blue.TM25RAY", 450.0, 0.01, 200),
                channel("yellow.TM25RAY", 570.0, 0.03, 200),
            ],
            ..Mixer::default()
        };
        m.own_split();
        assert!((m.fractions[0] - 0.25).abs() < 1e-9, "{:?}", m.fractions);
        m.refresh();
        let p = m.preview.clone().unwrap();
        assert!((p.lumens - 8.0).abs() < 1e-3, "{p:?}");
        assert!(solve_split(&m.channels[..1], 3000.0) == Err(SolveError::NotTwo));
        let (name, bytes) = build(&m.channels, &m.fractions, false).unwrap();
        assert_eq!(name, "blue_mix.TM25RAY");
        let back = load_channel(&name, bytes).unwrap();
        assert_eq!(back.rays.len(), 400);
        assert!((back.lumens() - 8.0).abs() < 1e-3);
    }
}
