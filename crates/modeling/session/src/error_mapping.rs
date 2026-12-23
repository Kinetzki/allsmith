//! The one place where errors from other components get their public code.

use std::io;

use allsmith_assembly_solver::JointCycle;
use allsmith_doc_model::DocError;
use allsmith_drawing_exporter::EncodeError;
use allsmith_kernel_proto::KernelError;
use allsmith_project_store::StoreError;
use allsmith_rebuilder::{FailureCode, FeatureFailure, RebuildError};
use serde_json::{Map, Value, json};

use crate::{ErrorCode, SessionError};

impl From<DocError> for SessionError {
    fn from(error: DocError) -> Self {
        let (code, details) = match &error {
            DocError::InvalidArgs { field, .. } => (ErrorCode::InvalidArgs, json!({ "field": field })),
            DocError::NotFound { what, id } => (ErrorCode::NotFound, json!({ "what": what, "id": id })),
            DocError::CorruptFile { file, .. } => (ErrorCode::CorruptFile, json!({ "file": file })),
            DocError::UnsupportedSchemaVersion { found, supported } => {
                (ErrorCode::UnsupportedSchemaVersion, json!({ "found": found, "supported": supported }))
            }
        };
        Self::new(code, error.to_string()).with_details(details)
    }
}

impl From<FeatureFailure> for SessionError {
    /// Used when the failure refuses the whole change.
    fn from(failure: FeatureFailure) -> Self {
        let code = match failure.code {
            FailureCode::BuildFailed => ErrorCode::BuildFailed,
            FailureCode::SketchConflict => ErrorCode::SketchConflict,
            FailureCode::RefLost => ErrorCode::RefLost,
            FailureCode::RefAmbiguous => ErrorCode::RefAmbiguous,
            FailureCode::ImportFailed => ErrorCode::ImportFailed,
            FailureCode::KernelCrash => ErrorCode::KernelCrash,
            FailureCode::KernelTimeout => ErrorCode::KernelTimeout,
            FailureCode::KernelUnavailable => ErrorCode::KernelUnavailable,
        };
        let mut details = match failure.details {
            Value::Object(details) => details,
            _ => Map::new(),
        };
        details.insert("feature".into(), json!(failure.feature));
        Self::new(code, failure.message).with_details(Value::Object(details))
    }
}

impl From<RebuildError> for SessionError {
    fn from(error: RebuildError) -> Self {
        match error {
            RebuildError::Refused(failure) => failure.into(),
            RebuildError::Stopped => Self::new(ErrorCode::Cancelled, "the operation was cancelled"),
        }
    }
}

impl From<KernelError> for SessionError {
    fn from(error: KernelError) -> Self {
        let code = match &error {
            KernelError::Rejected { .. } => ErrorCode::BuildFailed,
            KernelError::RefLost { .. } => ErrorCode::RefLost,
            KernelError::RefAmbiguous { .. } => ErrorCode::RefAmbiguous,
            KernelError::ImportFailed { .. } => ErrorCode::ImportFailed,
            KernelError::UnknownState | KernelError::Crash => ErrorCode::KernelCrash,
            KernelError::Timeout => ErrorCode::KernelTimeout,
            KernelError::Unavailable { .. } => ErrorCode::KernelUnavailable,
        };
        Self::new(code, error.to_string())
    }
}

impl From<JointCycle> for SessionError {
    fn from(cycle: JointCycle) -> Self {
        Self::new(ErrorCode::JointCycle, cycle.to_string()).with_details(json!({ "joints": cycle.joints }))
    }
}

impl From<EncodeError> for SessionError {
    fn from(error: EncodeError) -> Self {
        let code = match &error {
            EncodeError::PageTooLarge { .. } => ErrorCode::InvalidArgs,
            EncodeError::Failed(_) => {
                tracing::error!(%error, "a sheet could not be encoded");
                ErrorCode::Internal
            }
        };
        Self::new(code, error.to_string())
    }
}

/// For hosts, which open the folder before there is a session.
pub fn while_opening(error: StoreError) -> SessionError {
    match &error {
        StoreError::Io { path, source } => {
            tracing::warn!(path, %source, "a project folder could not be opened");
            if source.kind() == io::ErrorKind::NotFound {
                SessionError::new(ErrorCode::NotFound, "the project folder no longer exists")
            } else {
                SessionError::new(ErrorCode::Internal, "the project folder could not be opened")
            }
        }
        _ => while_reading(error),
    }
}

pub(crate) fn while_reading(error: StoreError) -> SessionError {
    from_store(error, ErrorCode::Internal)
}

pub(crate) fn while_importing(error: StoreError) -> SessionError {
    from_store(error, ErrorCode::ImportFailed)
}

pub(crate) fn while_writing(error: StoreError) -> SessionError {
    from_store(error, ErrorCode::SaveFailed)
}

/// `for_io` is the code when the disk failed, rather than the request being wrong.
fn from_store(error: StoreError, for_io: ErrorCode) -> SessionError {
    let (code, details) = match &error {
        StoreError::Locked => (ErrorCode::ProjectLocked, Value::Null),
        StoreError::Corrupt { path, .. } => (ErrorCode::CorruptFile, json!({ "file": path })),
        StoreError::TooLarge { path } => (ErrorCode::FileTooLarge, json!({ "file": path })),
        StoreError::ExternalChange { paths } => (ErrorCode::ExternalChangeConflict, json!({ "files": paths })),
        StoreError::OutsideProject { .. } => (ErrorCode::PathOutsideProject, Value::Null),
        StoreError::AlreadyExists { .. } => (ErrorCode::FileExists, Value::Null),
        StoreError::Io { path, source } => {
            tracing::warn!(path, %source, "file access failed");
            match source.kind() {
                io::ErrorKind::InvalidFilename => {
                    return SessionError::new(ErrorCode::InvalidArgs, format!("{path} is not a usable file path"));
                }
                io::ErrorKind::NotFound if for_io != ErrorCode::SaveFailed => {
                    return SessionError::new(ErrorCode::NotFound, format!("{path} does not exist"));
                }
                _ => (for_io, Value::Null),
            }
        }
    };
    SessionError::new(code, error.to_string()).with_details(details)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t_shell_01_trouble_with_a_folder_gets_its_own_code_and_plain_words() {
        let io = |kind| StoreError::Io { path: "project".to_owned(), source: io::Error::from(kind) };
        let file = "project.json".to_owned();
        let cases = [
            (StoreError::Locked, ErrorCode::ProjectLocked),
            (StoreError::Corrupt { path: file.clone(), reason: "cut off".to_owned() }, ErrorCode::CorruptFile),
            (StoreError::TooLarge { path: file }, ErrorCode::FileTooLarge),
            (io(io::ErrorKind::NotFound), ErrorCode::NotFound),
            (io(io::ErrorKind::PermissionDenied), ErrorCode::Internal),
        ];
        for (failure, code) in cases {
            let cause = failure.to_string();
            let shown = while_opening(failure);
            assert_eq!(shown.code, code, "{cause}");
            assert!(!shown.message.contains("os error"), "{}", shown.message);
        }
    }
}
