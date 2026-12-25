//! Carries changes of a circuit over to its board (D42). Nothing here performs I/O.

mod copper;
mod follow;
mod heirs;

pub use follow::{follow, follow_with_copper};
pub use heirs::successor;
