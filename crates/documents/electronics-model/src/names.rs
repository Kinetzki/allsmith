use std::{fmt, str::FromStr, sync::Arc};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use ts_rs::TS;

use crate::text_form::text_form;

/// A net is known by its name, on every page and on the board (D41).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(transparent)]
#[ts(export, type = "string")]
pub struct NetName(Arc<str>);

impl NetName {
    pub fn new(name: &str) -> Self {
        Self(name.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// By the last part of its name, because the part before it is the page.
    pub fn is_ground(&self) -> bool {
        is_ground(self.0.rsplit('/').next().unwrap_or_default())
    }
}

/// Whether a net or pin of this name is ground, as KiCad tells it (`ERC_TESTER::TestGroundPins`).
pub fn is_ground(name: &str) -> bool {
    let name = name.to_ascii_uppercase();
    name.contains("GND") || name == "EARTH" || name.starts_with("EARTH_") || name == "VSS" || name == "VSSA"
}

impl From<&str> for NetName {
    fn from(name: &str) -> Self {
        Self::new(name)
    }
}

impl fmt::Display for NetName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Debug for NetName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", &*self.0)
    }
}

/// Library and name of a symbol or footprint, such as `Device:R`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, TS)]
#[ts(export, type = "string")]
pub struct LibraryRef {
    pub library: String,
    pub name: String,
}

impl LibraryRef {
    pub fn new(library: impl Into<String>, name: impl Into<String>) -> Self {
        Self { library: library.into(), name: name.into() }
    }

    /// A part that was described or taken from a file, whether it is only in the project or also in the user's own
    /// library (D51).
    pub fn own(name: impl Into<String>) -> Self {
        Self::new(Self::OWN, name)
    }

    /// The user's own library.
    pub const OWN: &str = "Own";
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{0:?} is not of the form `Library:Name`")]
pub struct NotALibraryRef(String);

impl fmt::Display for LibraryRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.library, self.name)
    }
}

impl FromStr for LibraryRef {
    type Err = NotALibraryRef;
    fn from_str(text: &str) -> Result<Self, NotALibraryRef> {
        match text.split_once(':') {
            Some((library, name)) if !library.is_empty() && !name.is_empty() => Ok(Self::new(library, name)),
            _ => Err(NotALibraryRef(text.to_owned())),
        }
    }
}

text_form!(LibraryRef, "LibraryRef", "library and name, such as `Device:R`");

/// Sorts references as people read them, `R2` before `R10`.
pub fn reading_order(reference: &str) -> impl Ord + use<> {
    let mut parts = Vec::new();
    let mut rest = reference;
    while !rest.is_empty() {
        let (letters, after) = rest.split_at(rest.find(|letter: char| letter.is_ascii_digit()).unwrap_or(rest.len()));
        let (digits, next) = after.split_at(after.find(|letter: char| !letter.is_ascii_digit()).unwrap_or(after.len()));
        let digits = digits.trim_start_matches('0');
        // Of two numbers the longer one is larger, whatever its size.
        parts.push((letters.to_lowercase(), digits.len(), digits.to_owned()));
        rest = next;
    }
    (parts, reference.to_owned())
}
