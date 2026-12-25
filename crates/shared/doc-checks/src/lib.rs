//! The error of all documents, lookups by id, and the checks on single values that they share.

mod error;
mod lookup;
mod values;

pub use error::DocError;
pub use lookup::{Identified, find, find_mut, not_found, position, remove};
pub use values::{
    Check, MAX_NAME_CHARS, MAX_TEXT_CHARS, Within, ensure, invalid, name, optional_name, text, unique_ids, unused_id,
};
