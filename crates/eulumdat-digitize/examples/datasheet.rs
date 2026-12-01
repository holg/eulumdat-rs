//! The luminaire data a datasheet PDF gives, per field, with page, context
//! and the text each value was read from.
//!
//! cargo run -p eulumdat-digitize --features pdf --example datasheet -- sheet.pdf

use eulumdat_digitize::datasheet::facts_of_file;
use eulumdat_digitize::pdf::PdfFile;

fn main() {
    let path = std::env::args().nth(1).expect("PDF path");
    let file = PdfFile::open(&std::fs::read(&path).expect("read")).expect("open");
    // DUMP_CELLS=<page>: the lines of cells of that page (1-based)
    if let Some(p) = std::env::var("DUMP_CELLS")
        .ok()
        .and_then(|p| p.parse::<usize>().ok())
    {
        let page = file.page(p - 1).expect("page");
        for line in eulumdat_digitize::datasheet::cells(&page.texts) {
            let row: Vec<String> = line
                .iter()
                .map(|c| format!("[{:.0},{:.0} {}]", c.rect.x0, c.rect.y1, c.text))
                .collect();
            println!("{}", row.join(" "));
        }
        return;
    }
    for f in facts_of_file(&file, 40) {
        println!(
            "{:<12} {:>12} {:<5} p{} {}{}  « {} »",
            f.field.key(),
            f.value.text(),
            f.field.unit(),
            f.page + 1,
            if f.labelled { "✓ " } else { "  " },
            f.context,
            f.source.chars().take(70).collect::<String>()
        );
    }
}
