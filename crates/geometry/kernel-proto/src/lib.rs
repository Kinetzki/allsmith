//! Messages between the core and the geometry worker, and the `Kernel` port.

mod error;
mod frame;
mod measurement;
mod message;
mod outline;
#[cfg(feature = "testing")]
pub mod testing;
mod topology;
mod view;

pub use error::KernelError;
pub use frame::{FrameError, MAX_FRAME_BYTES, read_frame, write_frame};
pub use measurement::*;
pub use message::*;
pub use outline::*;
pub use topology::*;
pub use view::*;

/// The geometry service as the rest of the core sees it. Calls block until answered.
pub trait Kernel: Send + Sync {
    fn call(&self, request: KernelRequest) -> Result<KernelResponse, KernelError>;
}
