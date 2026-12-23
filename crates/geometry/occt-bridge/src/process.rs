use crate::{OcctError, ffi::bridge};

/// Sends everything later written to stdout by C++ or `println!` to stderr, routes OCCT's
/// messages there too, and turns off crash dialogs. A process that needs its stdout must
/// duplicate the handle first.
pub fn prepare_process() -> Result<(), OcctError> {
    Ok(bridge::prepare_process()?)
}
