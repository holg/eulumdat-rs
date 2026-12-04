//! A spectrum from a chart: the page drawn, its pictures decoded, the
//! curve cut to the axis, the files written.

use super::*;
use eulumdat_digitize::pdf::{PathItem, TextRun};

fn image(width: u32, height: u32, rgb: Vec<u8>) -> ImageItem {
    ImageItem {
        x0: 10.0,
        y0: 20.0,
        x1: 10.0 + f64::from(width),
        y1: 20.0 + f64::from(height),
        width,
        height,
        data: ImageData::Rgb(rgb),
        mask: None,
        flip_x: false,
        flip_y: false,
        skewed: false,
    }
}

#[test]
fn a_page_drawn_in_its_painting_order() {
    let items = PageItems {
        width: 200.0,
        height: 100.0,
        texts: vec![TextRun {
            text: "R & D <1>".into(),
            x: 5.0,
            y: 90.0,
            size: 8.0,
            width: 30.0,
            turn: 0,
        }],
        paths: vec![PathItem {
            subpaths: vec![vec![(0.0, 0.0), (50.0, 50.0)]],
            stroke: Some([255, 0, 0]),
            fill: None,
            width: 1.0,
            dashed: false,
            even_odd: false,
        }],
        images: vec![image(2, 1, vec![0, 0, 255, 0, 255, 0])],
        order: vec![Painted::Path(0), Painted::Image(0)],
        notes: Vec::new(),
    };
    let svg = page_svg(&items, &[Some("data:image/png;base64,AA".into())]);
    // the path first, the picture over it, the text escaped and fitted
    let (path, picture) = (svg.find("<path").unwrap(), svg.find("<image").unwrap());
    assert!(path < picture, "{svg}");
    assert!(svg.contains("stroke=\"#ff0000\""));
    assert!(svg.contains("R &amp; D &lt;1&gt;"));
    assert!(svg.contains("textLength=\"30.00\""));
    // a picture that could not be decoded is left out
    assert!(!page_svg(&items, &[None]).contains("<image"));
}

#[test]
fn page_pictures_decoded_with_mask_and_flip() {
    // blue, green in one row; mirrored: green, blue
    let mut im = image(2, 1, vec![0, 0, 255, 0, 255, 0]);
    im.flip_x = true;
    im.mask = Some(MaskData::Gray {
        width: 1,
        height: 1,
        data: vec![128],
    });
    let (d, url) = decode_page_image(&im).expect("decoded");
    assert_eq!((d.width, d.height), (2, 1));
    assert_eq!(d.rgba, vec![0, 255, 0, 128, 0, 0, 255, 128]);
    assert!(url.starts_with("data:image/png;base64,"));
    // a size that does not fit its pixels is no picture
    assert!(decode_page_image(&image(3, 3, vec![0; 6])).is_none());
    // where it lies on the page
    let p = placed(&im, &d);
    assert_eq!((p.x0, p.y1, p.width), (10.0, 21.0, 2));
}

#[test]
fn a_click_takes_the_coloured_pixel_nearest() {
    // 9 × 9 white, a red pixel at (6, 4), a grey one at (4, 4)
    let mut rgba = vec![255u8; 9 * 9 * 4];
    let set = |rgba: &mut Vec<u8>, x: usize, y: usize, c: [u8; 3]| {
        let o = (y * 9 + x) * 4;
        rgba[o..o + 3].copy_from_slice(&c);
    };
    set(&mut rgba, 6, 4, [220, 20, 30]);
    set(&mut rgba, 4, 4, [90, 90, 90]);
    assert_eq!(colour_at(9, 9, &rgba, 4.0, 4.0), Some([220, 20, 30]));
    // nothing coloured within 3 px
    assert_eq!(colour_at(9, 9, &rgba, 1.0, 8.0), None);
}

#[test]
fn a_crop_keeps_its_part_of_the_picture() {
    let rgba: Vec<u8> = (0..40 * 30).flat_map(|i| [i as u8, 0, 0, 255]).collect();
    let r = Rect::new((10.0, 5.0), (35.0, 28.0));
    let (x0, y0, w, h, part) = crop_rgba(40, 30, &rgba, Some(r));
    assert_eq!((x0, y0, w, h), (10, 5, 25, 23));
    assert_eq!(part.len(), 25 * 23 * 4);
    assert_eq!(part[0], (5 * 40 + 10) as u8);
    // a box under 20 px is the whole picture
    let small = Rect::new((0.0, 0.0), (10.0, 10.0));
    assert_eq!(crop_rgba(40, 30, &rgba, Some(small)).2, 40);
}

#[test]
fn a_curve_cut_to_its_axis_peaks_at_one() {
    let s = Sampled {
        wavelengths: (370..=400).map(f64::from).collect(),
        values: (370..=400).map(|w| f64::from(w - 360) / 40.0).collect(),
        gaps_nm: 3,
    };
    let c = clip(s, 390.0, 380.0);
    assert_eq!(c.wavelengths.first(), Some(&380.0));
    assert_eq!(c.wavelengths.last(), Some(&390.0));
    assert_eq!(c.values.last(), Some(&1.0));
    assert_eq!(c.gaps_nm, 3);
    // a cut with nothing left keeps the curve
    let s = Sampled {
        wavelengths: vec![500.0, 501.0],
        values: vec![0.5, 1.0],
        gaps_nm: 0,
    };
    assert_eq!(clip(s.clone(), 600.0, 700.0), s);
}

#[test]
fn names_and_files_of_a_traced_spectrum() {
    assert_eq!(file_stem("XE-G.datasheet.pdf"), "XE-G.datasheet");
    assert_eq!(safe_file_name("Cree XE-G / Amber"), "Cree_XE-G___Amber");
    assert_eq!(safe_file_name("//"), "spectrum");
    let t = &eulumdat_i18n::Locale::for_code("en").ui.digitize;
    let s = Sampled {
        wavelengths: (500..=700).map(f64::from).collect(),
        values: (500..=700)
            .map(|w| (-(f64::from(w) - 600.0).powi(2) / 800.0).exp())
            .collect(),
        gaps_nm: 4,
    };
    let traced = traced_from(&s, t.kind_vector.clone(), t);
    assert_eq!(
        traced.summary,
        "201 values, 500–700 nm, from the drawn curve (exact)"
    );
    assert!(traced.peaks.contains("600"), "{}", traced.peaks);
    assert_eq!(traced.notes.len(), 1);
    // TM-27: read back with the same points
    let spdx = spdx_text(
        &traced,
        "Amber",
        "Cree",
        "XE-G.pdf, page 60",
        Some("2026-12-03".into()),
    )
    .expect("written");
    let back = eulumdat::atla::spdx::parse(&spdx).expect("read back");
    assert_eq!(back.wavelengths.len(), 201);
    assert!(spdx.contains("Digitized from XE-G.pdf, page 60 with Candelabra"));
    assert!(spd_text(&traced, "Amber", "XE-G.pdf").contains("XE-G.pdf"));
    assert!(preview_svg(&traced).contains("<polyline"));
}

#[test]
fn box_edges_give_an_axis() {
    let r = Rect::new((100.0, 0.0), (400.0, 50.0));
    let cal = edges_calibration(r, 380.0, 780.0).expect("an axis");
    assert!((cal.x.value(250.0) - 580.0).abs() < 1e-9);
    assert!(edges_calibration(r, 700.0, 400.0).is_none());
}

#[test]
fn a_digitization_recorded_and_read_back() {
    let p = Preset {
        page: 2,
        rect: Some(Rect::new((10.0, 20.0), (300.0, 200.0))),
        colour: Some([0xff, 0xd1, 0x1e]),
        seed: Some((120.5, 80.25)),
        ticks: Some((380.0, 780.0)),
    };
    let line = provenance_line(Some("doc-1"), &p);
    let text = with_provenance("# name: amber\n400 0.1\n500 1\n", &line);
    assert!(text.starts_with("# name: amber\n# digitize: doc=doc-1; page=3"));
    let (doc, back) = provenance(&text).expect("recorded");
    assert_eq!(doc.as_deref(), Some("doc-1"));
    assert_eq!(back, p);
    // done again: one line
    let again = with_provenance(&text, &line);
    assert_eq!(again.matches("# digitize:").count(), 1);
    assert!(provenance("400 0.1\n").is_none());
}
