//! Project documents, the commands that change them, and their validation.
//!
//! Lengths are stored in millimetres and angles in degrees. Nothing here performs I/O.

pub mod assembly;
pub mod command;
pub mod drawing;
pub mod feature;
pub mod files;
pub mod fits;
pub mod geometry;
pub mod limits;
pub mod look;
pub mod note;
pub mod number;
pub mod part;
pub mod project;
pub mod reference;
pub mod sketch;
#[cfg(feature = "testing")]
pub mod testing;

mod apply;
mod dependencies;
mod formulas;
mod lookup;
mod naming;
mod validate;

pub use allsmith_doc_checks::DocError;
pub use allsmith_ids::*;
pub use apply::{apply, edited_sketch, settle};
pub use assembly::*;
pub use command::*;
pub use dependencies::{creates_bodies, needs};
pub use drawing::*;
pub use feature::*;
pub use fits::*;
pub use formulas::Formulas;
pub use geometry::*;
pub use look::*;
pub use naming::{name_from, next_name, without_number};
pub use note::*;
pub use number::*;
pub use part::*;
pub use project::*;
pub use reference::*;
pub use sketch::*;
pub use validate::validate;
