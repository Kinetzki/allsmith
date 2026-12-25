use schemars::JsonSchema;
use serde::Serialize;
use thiserror::Error;
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum KicadError {
    #[error("{file} cannot be read: line {line}: {reason}")]
    Unreadable { file: String, line: u32, reason: String },
    #[error("{file} was written by another version of KiCad ({found}); allsmith reads the files of KiCad 8, 9 and 10")]
    Version { file: String, found: String },
}

/// Something in a file of KiCad that allsmith does not know.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[ts(export)]
pub struct LeftOut {
    pub file: String,
    /// Such as `teardrops`.
    pub what: String,
    pub count: u32,
    /// Where the first one stands.
    pub line: u32,
}
