//! Candelabra on the desktop.
//!
//!   candelabra                                   the app
//!   candelabra road.ldt                          the app with a luminaire (and its diagrams)
//!   candelabra --screen sensors --link "sensor=demo"
//!   candelabra --screen gallery --shot out.png [--size 1000x1400] [--dark] [--lang de] [--whole]
//!
//!   candelabra --screen picture-colours --open chart.png --shot out.png \
//!       --send '{"node":"picture","e":"pointer","phase":"down","x":20,"y":20}' …
//!
//! `--shot` draws the screen off screen and writes a PNG (no window);
//! `--wire` sends every event and patch through JSON; `--save-dir DIR`
//! writes reports there without asking; `--seconds N` closes the window
//! after N seconds and says how many frames it drew. For a picture:
//! `--press NODE` presses a button, `--open FILE` gives the screen a file as
//! its file dialog would, `--send JSON` sends an event as the protocol
//! writes it; each waits for what the screen makes of it (`--wait S`: at
//! most that long, 5 s when not given). `--assets DIR` (or the variable
//! `CANDELABRA_ASSETS`) names a folder with the app's own files (`ocr/` with
//! the text recognition: `scripts/fetch-ocr-models.py` fetches it).

fn main() {
    candelabra_desktop::run::main();
}
