//! AutoLISP scripting for photometric data: acadlisp (the interpreter of
//! gldf.icu and bimifc.de) with functions for luminaires.
//!
//! The pattern of `gldf-rs-lisp` and `bimifc-lisp` (a state, foreign
//! functions in upper case: `LDT-…`, `APP-…`, `CAMERA-…`), with one
//! difference: the state ([`EulumdatState`]: the luminaire scripts work on,
//! what the host is asked to do) is held by the functions themselves
//! ([`Shared`]), not in the interpreter's user data, so an interpreter made
//! by `gldf_rs_lisp::create_gldf_interpreter` can take these functions too
//! ([`register`]) and one script works on a luminaire and a GLDF product. The crate knows no window and
//! no browser: a host (the app's Lisp console, a command line, tests)
//! carries out the [`AppCommand`]s a script leaves.
//!
//! ```lisp
//! (LDT-LOAD "road.ldt")             ; or (LDT-PARSE text)
//! (LDT-FLUX)                        ; 33200.0
//! (LDT-SET-NAME "Road, 2nd variant")
//! (LDT-SCALE 1.1)                   ; every intensity 10 % up
//! (APP-SHOW "diagrams" "view" "polar")
//! (CAMERA-ANIMATE 0 1.6 8  0 0 0  2000)
//! ```

pub use acadlisp;
use acadlisp::{Expr, ForeignContext, Interpreter};
use eulumdat::{Eulumdat, IesExporter, IesParser, PhotometricCalculations};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex, MutexGuard};

/// What a script asks its host to do; carried out after the script (the
/// interpreter itself is synchronous: `SLEEP` waits between the commands
/// when the host plays them back).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AppCommand {
    /// Show a tool of the app, in the state of its link (`key value …`).
    Show {
        route: String,
        link: Vec<(String, String)>,
    },
    /// Put the camera of the 3D view (the Light scene) at `eye`, looking at
    /// `target` (metres).
    CameraSet { eye: [f64; 3], target: [f64; 3] },
    /// Move the camera there over `duration_ms`.
    CameraAnimate {
        eye: [f64; 3],
        target: [f64; 3],
        duration_ms: f64,
    },
    /// Wait before the next command.
    Sleep { duration_ms: f64 },
    /// Save a file the script made (the host asks where).
    Save { name: String, text: String },
}

/// What the interpreter's functions work on.
#[derive(Debug, Default)]
pub struct EulumdatState {
    /// The luminaire (`None` until one is loaded or given by the host).
    pub ldt: Option<Eulumdat>,
    /// Its file name.
    pub name: String,
    /// A script loaded or changed it (the host takes it over then).
    pub changed: bool,
    /// What the host is asked to do, in order.
    pub commands: Vec<AppCommand>,
}

/// The functions' state, shared by them and the host.
pub type Shared = Arc<Mutex<EulumdatState>>;

/// An interpreter with every function of this crate, and their state.
pub fn create_interpreter() -> (Interpreter, Shared) {
    let mut interp = Interpreter::new();
    let state = register(&mut interp);
    (interp, state)
}

/// Add this crate's functions to `interp` (made by another domain crate:
/// its state stays in the user data) and hand back their state.
pub fn register(interp: &mut Interpreter) -> Shared {
    let state: Shared = Arc::new(Mutex::new(EulumdatState::default()));
    functions::register_all(interp, &state);
    state
}

/// The functions' state, for the host to read and set. Let the guard go
/// before a script runs: the functions take the same lock (a guard kept
/// across a run waits for itself).
pub fn state(shared: &Shared) -> MutexGuard<'_, EulumdatState> {
    shared.lock().unwrap_or_else(|e| e.into_inner())
}

/// The names of the functions this crate adds (for a console's help).
pub fn function_names() -> Vec<&'static str> {
    functions::NAMES.iter().map(|(n, _)| *n).collect()
}

/// One line on each function (for a console's help).
pub fn function_help() -> &'static [(&'static str, &'static str)] {
    &functions::NAMES
}

mod functions;

#[cfg(test)]
mod tests;
