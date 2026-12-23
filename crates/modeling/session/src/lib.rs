//! Owns the open project and applies every change as one undoable transaction.

mod admission;
mod api;
mod assemblies;
mod drawings;
mod error;
mod error_mapping;
mod exchange;
mod history;
mod labels;
mod listeners;
mod live_kernel;
mod model;
mod persistence;
mod published;
mod queries;
mod scene;
mod session;
#[cfg(feature = "testing")]
pub mod testing;
mod transaction;
mod view_cache;
mod workshop;
mod writer;

pub use api::*;
pub use error::{ErrorCode, SessionError};
pub use error_mapping::while_opening;
pub use session::{Session, SessionDeps};
pub use transaction::Transaction;
