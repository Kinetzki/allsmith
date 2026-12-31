//! Finds symbols and footprints in the library that ships with allsmith and in the user's own, and 3D shapes in an
//! installed KiCad.

mod folders;
mod library;
mod own;
mod packed;
pub mod packing;
mod search;
mod shapes;
mod similar;
mod source;
#[cfg(feature = "testing")]
pub mod testing;

pub use folders::Folders;
pub use library::{PartLibrary, Places};
pub use own::{OwnState, SkippedFile};
pub use shapes::{KicadShapes, ShapeError};
pub use similar::SimilarPart;
pub use source::{Entry, Library, LibraryError, OwnPart, PartKind, PartSimulation, PartSource, Query, SearchPage};
