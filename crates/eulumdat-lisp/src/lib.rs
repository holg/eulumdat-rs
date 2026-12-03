//! AutoLISP scripting for photometric data: acadlisp (the interpreter of
//! gldf.icu and bimifc.de) with functions for luminaires.
//!
//! The same pattern as `gldf-rs-lisp` and `bimifc-lisp`: the interpreter
//! gets a state ([`EulumdatState`]: the luminaire scripts work on, what the
//! host is asked to do) as its user data, and a set of foreign functions in
//! upper case (`LDT-…`, `APP-…`, `CAMERA-…`). The crate knows no window and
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

/// An interpreter with every function of this crate, on an empty state.
pub fn create_interpreter() -> Interpreter {
    let mut interp = Interpreter::new();
    interp.user_data = Box::new(EulumdatState::default());
    functions::register_all(&mut interp);
    interp
}

/// The interpreter's state (`None` when it was made elsewhere).
pub fn state(interp: &mut Interpreter) -> Option<&mut EulumdatState> {
    interp.user_data.downcast_mut::<EulumdatState>()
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
