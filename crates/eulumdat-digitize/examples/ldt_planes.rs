//! The C0 / C90 / C180 / C270 planes of an LDT every 5° of γ (0…85), as
//! JSON `{"0": [...], "90": [...], ...}` (the library's own sampling, any
//! symmetry): for comparing a digitized LDT with the one its chart came from.
//!
//! cargo run -p eulumdat-digitize --example ldt_planes -- file.ldt

fn main() {
    let path = std::env::args().nth(1).expect("LDT path");
    let l = eulumdat::Eulumdat::from_file(&path).expect("read LDT");
    let planes: Vec<String> = [0.0, 90.0, 180.0, 270.0]
        .iter()
        .map(|c| {
            let v: Vec<String> = (0..18)
                .map(|k| format!("{:.2}", l.sample(*c, k as f64 * 5.0)))
                .collect();
            format!("\"{c}\": [{}]", v.join(", "))
        })
        .collect();
    println!("{{{}}}", planes.join(", "));
}
