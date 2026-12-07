//! Prints `candelabra.config.json` with every key at its usual value.
fn main() {
    print!("{}", eulumdat_app::config::Config::default_text());
}
