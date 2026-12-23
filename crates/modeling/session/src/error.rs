use serde::Serialize;
use serde_json::Value;
use thiserror::Error;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[ts(export)]
pub enum ErrorCode {
    InvalidArgs,
    NotFound,
    StaleRevision,
    BuildFailed,
    SketchConflict,
    JointCycle,
    RefLost,
    RefAmbiguous,
    ImportFailed,
    NothingToUndo,
    NothingToRedo,
    Cancelled,
    KernelCrash,
    KernelTimeout,
    KernelUnavailable,
    ProjectLocked,
    RecoveryPending,
    CorruptFile,
    UnsupportedSchemaVersion,
    FileTooLarge,
    SaveFailed,
    ExternalChangeConflict,
    PathOutsideProject,
    FileExists,
    Internal,
}

/// Safe to show to users and agents. The technical cause is logged where it happens.
#[derive(Debug, Clone, PartialEq, Serialize, TS, Error)]
#[error("{message}")]
#[ts(export)]
pub struct SessionError {
    pub code: ErrorCode,
    pub message: String,
    /// Specifics such as the current revision or the conflicting constraints.
    #[ts(type = "unknown")]
    pub details: Value,
}

impl SessionError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self { code, message: message.into(), details: Value::Null }
    }

    pub fn with_details(mut self, details: Value) -> Self {
        self.details = details;
        self
    }
}
