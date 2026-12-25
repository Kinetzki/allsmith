use allsmith_electronics_model::{Footprint, LibraryRef, Symbol};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use ts_rs::TS;

use crate::{Folders, OwnState, ShapeError};

/// Where parts are found and copied from.
pub trait PartSource: Send + Sync {
    fn search(&self, query: &Query) -> Result<SearchPage, LibraryError>;
    fn symbol(&self, name: &LibraryRef) -> Result<Symbol, LibraryError>;
    fn footprint(&self, name: &LibraryRef) -> Result<Footprint, LibraryError>;
    /// The STEP file of a 3D shape, by the name that footprints give it.
    fn shape(&self, name: &str) -> Result<Vec<u8>, ShapeError>;
}

/// A source with a part of it that belongs to the user (D51).
pub trait Library: PartSource {
    fn own(&self) -> OwnState;
    /// Returns what the part is called there. A part that is there already is replaced only when asked.
    fn add(&self, part: OwnPart<'_>, replace: bool) -> Result<LibraryRef, LibraryError>;
    /// From now on, parts and 3D shapes come from these folders.
    fn look_in(&self, folders: &Folders);
}

#[derive(Debug, Clone, Copy)]
pub enum OwnPart<'p> {
    Symbol(&'p Symbol),
    Footprint(&'p Footprint),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PartKind {
    Symbol,
    Footprint,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Query {
    pub kind: PartKind,
    /// Words from names, descriptions and keywords. All of them have to fit.
    pub text: String,
    /// Counted from 0.
    #[serde(default)]
    pub page: u32,
}

impl Query {
    /// Whether all of its words occur in a text, whatever the case.
    pub fn fits(&self, text: &str) -> bool {
        let text = text.to_lowercase();
        self.text.to_lowercase().split_whitespace().all(|word| text.contains(word))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[ts(export)]
pub struct SearchPage {
    /// The best matches first.
    pub entries: Vec<Entry>,
    /// On all pages together.
    pub total: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[ts(export, rename = "LibraryEntry")]
pub struct Entry {
    pub name: LibraryRef,
    pub description: String,
    /// Pins or pads with different numbers. Those without a number are not counted.
    pub pins: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LibraryError {
    #[error("the library has no {kind} {name}")]
    NotFound { kind: &'static str, name: LibraryRef },
    #[error("the library cannot be used: {reason}")]
    Unavailable { reason: String },
    #[error("{name} cannot be read: {reason}")]
    Unreadable { name: LibraryRef, reason: String },
    #[error("your library already has a part {name}")]
    Exists { name: LibraryRef },
    #[error("{name} could not be written into your library: {reason}")]
    NotWritten { name: LibraryRef, reason: String },
    #[error("your library has no folder yet. Choose one in the settings")]
    NoFolder,
}
