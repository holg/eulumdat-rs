//! What the designers read from an IFC model: storeys, rooms (name, m²,
//! height, luminaires), doors and photometries.
//! `cargo run -p eulumdat-ifc --example ifc_rooms -- model.ifc`

use eulumdat_ifc::Building;

fn main() {
    let path = std::env::args().nth(1).expect("model.ifc");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let b = Building::parse(&text).unwrap_or_else(|e| panic!("{path}: {e}"));
    for s in &b.storeys {
        println!("storey {:?} at {:.2} m", s.name, s.elevation);
    }
    for (i, r) in b.rooms.iter().enumerate() {
        let lums: Vec<_> = b.luminaires.iter().filter(|l| l.room == Some(i)).collect();
        let em = lums.iter().filter(|l| l.emergency).count();
        let with_ldt = lums.iter().filter(|l| l.photometry.is_some()).count();
        println!(
            "room {:?}: {:.2} m², {:.2} m high, {} luminaires ({} emergency, {} with photometry)",
            r.name,
            r.area,
            r.height,
            lums.len(),
            em,
            with_ldt
        );
    }
    let outside = b.luminaires.iter().filter(|l| l.room.is_none()).count();
    println!(
        "{} luminaires ({} in no room), {} doors ({} exits), {} windows, {} photometries",
        b.luminaires.len(),
        outside,
        b.doors.len(),
        b.doors.iter().filter(|d| d.exit()).count(),
        b.windows.len(),
        b.photometries.len()
    );
    for w in &b.warnings {
        println!("warning: {w}");
    }
}
