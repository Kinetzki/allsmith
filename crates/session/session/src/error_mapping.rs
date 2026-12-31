//! The one place where errors from other components get their public code.

use std::io;

use allsmith_assembly_solver::JointCycle;
use allsmith_circuit_drafter::DraftError;
use allsmith_doc_model::DocError;
use allsmith_drawing_exporter::EncodeError;
use allsmith_electronics_builder::Refusal;
use allsmith_fabrication_writer::FabricationError;
use allsmith_flat_files::{MAX_CURVES, NotCut, NotPrinted, NotRead};
use allsmith_kernel_proto::KernelError;
use allsmith_kicad_format::{KicadError, ProjectError, SaveError};
use allsmith_part_library::{LibraryError, ShapeError};
use allsmith_part_templates::TemplateError;
use allsmith_project_store::StoreError;
use allsmith_rebuilder::{FailureCode, FeatureFailure, RebuildError};
use allsmith_sketch_outline::SketchError;
use allsmith_sketch_tools::ToolError;
use serde_json::{Map, Value, json};

use crate::{ErrorCode, Problem, SessionError, problems::first_of};

impl From<DocError> for SessionError {
    fn from(error: DocError) -> Self {
        let (code, details) = match &error {
            DocError::InvalidArgs { field, .. } => (ErrorCode::InvalidArgs, json!({ "field": field })),
            DocError::SetupInvalid { field, .. } => (ErrorCode::SetupInvalid, json!({ "field": field })),
            DocError::NotFound { what, id } => (ErrorCode::NotFound, json!({ "what": what, "id": id })),
            DocError::ReferenceTaken { reference } => (ErrorCode::ReferenceTaken, json!({ "reference": reference })),
            DocError::Locked { reference } => (ErrorCode::Locked, json!({ "reference": reference })),
            DocError::NetsWouldJoin { names } => (ErrorCode::NetsWouldJoin, json!({ "names": names })),
            DocError::InUse { what, by } => (ErrorCode::InUse, json!({ "what": what, "by": by })),
            DocError::LimitReached { what, limit } => {
                (ErrorCode::LimitReached, json!({ "what": what, "limit": limit }))
            }
            DocError::CorruptFile { file, .. } => (ErrorCode::CorruptFile, json!({ "file": file })),
            DocError::UnsupportedSchemaVersion { found, supported } => {
                (ErrorCode::UnsupportedSchemaVersion, json!({ "found": found, "supported": supported }))
            }
        };
        Self::new(code, error.to_string()).with_details(details)
    }
}

impl From<allsmith_board_tools::ToolError> for SessionError {
    fn from(error: allsmith_board_tools::ToolError) -> Self {
        use allsmith_board_tools::ToolError;
        let (code, details) = match &error {
            ToolError::NotThere { what, name } => (ErrorCode::NotFound, json!({ "what": what, "id": name })),
            ToolError::Several { .. } | ToolError::TooFew { .. } => {
                (ErrorCode::InvalidArgs, json!({ "field": "components" }))
            }
            ToolError::Invalid { field, .. } => (ErrorCode::InvalidArgs, json!({ "field": field })),
            ToolError::NotWanted => (ErrorCode::Cancelled, Value::Null),
        };
        Self::new(code, error.to_string()).with_details(details)
    }
}

impl From<ToolError> for SessionError {
    fn from(error: ToolError) -> Self {
        let details = match &error {
            ToolError::Invalid { field, .. } => json!({ "field": field }),
            ToolError::TooLarge { at_most } => json!({ "at_most": at_most }),
            ToolError::TooNarrow { at, at_most } => json!({ "at": at, "at_most": at_most }),
            ToolError::Crosses { at } => json!({ "at": at }),
            ToolError::NotACorner | ToolError::NothingToTrim | ToolError::FollowsEdge | ToolError::NotOneChain => {
                Value::Null
            }
        };
        Self::new(ErrorCode::InvalidArgs, error.to_string()).with_details(details)
    }
}

impl From<SketchError> for SessionError {
    fn from(error: SketchError) -> Self {
        let details = match &error {
            SketchError::Open { at } | SketchError::Branch { at } | SketchError::OutlineCrosses { at } => {
                json!({ "at": at })
            }
            _ => Value::Null,
        };
        Self::new(ErrorCode::InvalidArgs, error.to_string()).with_details(details)
    }
}

impl From<NotCut> for SessionError {
    fn from(error: NotCut) -> Self {
        let details = match &error {
            NotCut::Open { at } => json!({ "at": at }),
            NotCut::Nothing => Value::Null,
        };
        Self::new(ErrorCode::InvalidArgs, error.to_string()).with_details(details)
    }
}

impl From<NotPrinted> for SessionError {
    fn from(error: NotPrinted) -> Self {
        let (code, details) = match &error {
            NotPrinted::NotClosed { name } => (ErrorCode::BuildFailed, json!({ "part": name })),
            NotPrinted::Failed(_) => {
                tracing::error!(%error, "a file for a 3D printer could not be made");
                (ErrorCode::Internal, Value::Null)
            }
        };
        Self::new(code, error.to_string()).with_details(details)
    }
}

impl From<TemplateError> for SessionError {
    fn from(error: TemplateError) -> Self {
        Self::new(ErrorCode::InvalidArgs, error.to_string()).with_details(json!({ "field": error.field }))
    }
}

impl From<Refusal> for SessionError {
    fn from(refusal: Refusal) -> Self {
        let message = refusal.to_string();
        match refusal {
            Refusal::Document(error) => error.into(),
            Refusal::RuleBroken(problems) => {
                let problems: Vec<_> = problems.iter().map(Problem::from).collect();
                Self::new(ErrorCode::RuleBroken, message).with_details(first_of(&problems))
            }
        }
    }
}

impl From<DraftError<LibraryError>> for SessionError {
    fn from(error: DraftError<LibraryError>) -> Self {
        let details = match &error {
            DraftError::Refused(_) | DraftError::Parts(_) => Value::Null,
            DraftError::AmbiguousPin { pin, numbers } => json!({ "pin": pin, "numbers": numbers }),
        };
        match error {
            DraftError::Refused(error) => error.into(),
            DraftError::Parts(error) => error.into(),
            DraftError::AmbiguousPin { .. } => {
                Self::new(ErrorCode::AmbiguousPin, error.to_string()).with_details(details)
            }
        }
    }
}

impl From<LibraryError> for SessionError {
    fn from(error: LibraryError) -> Self {
        let (code, details) = match &error {
            LibraryError::NotFound { kind, name } => (ErrorCode::NotFound, json!({ "what": kind, "id": name })),
            LibraryError::NoModelFile { name } => (ErrorCode::NotFound, json!({ "what": "model file", "id": name })),
            LibraryError::Unavailable { .. } => (ErrorCode::LibraryUnavailable, Value::Null),
            LibraryError::Unreadable { name, .. } => (ErrorCode::LibraryUnavailable, json!({ "id": name })),
            LibraryError::Exists { name } => (ErrorCode::FileExists, json!({ "id": name })),
            LibraryError::NotWritten { name, .. } => (ErrorCode::SaveFailed, json!({ "id": name })),
            LibraryError::NoFolder => (ErrorCode::SaveFailed, Value::Null),
        };
        Self::new(code, error.to_string()).with_details(details)
    }
}

impl From<ShapeError> for SessionError {
    fn from(error: ShapeError) -> Self {
        let (code, details) = match &error {
            ShapeError::NotFound { name } => (ErrorCode::NotFound, json!({ "what": "3D shape", "id": name })),
            ShapeError::NoFolder => (ErrorCode::LibraryUnavailable, Value::Null),
            ShapeError::Unreadable { name, .. } => (ErrorCode::LibraryUnavailable, json!({ "id": name })),
        };
        Self::new(code, error.to_string()).with_details(details)
    }
}

impl From<FabricationError> for SessionError {
    fn from(error: FabricationError) -> Self {
        let (code, details) = match &error {
            FabricationError::NoOutline { .. } => (ErrorCode::NoOutline, Value::Null),
            FabricationError::NotATurn { reference, .. } => (ErrorCode::InvalidArgs, json!({ "reference": reference })),
            FabricationError::Packing(_) => {
                tracing::error!(%error, "a board could not be packed for manufacturing");
                (ErrorCode::Internal, Value::Null)
            }
        };
        Self::new(code, error.to_string()).with_details(details)
    }
}

impl From<NotRead> for SessionError {
    fn from(error: NotRead) -> Self {
        let (code, details) = match &error {
            NotRead::TooLarge => (ErrorCode::FileTooLarge, Value::Null),
            NotRead::TooManyCurves { count } => {
                (ErrorCode::ImportFailed, json!({ "count": count, "at_most": MAX_CURVES }))
            }
            NotRead::Nothing { left_out } => (ErrorCode::ImportFailed, json!({ "left_out": left_out })),
            NotRead::NotDxf { .. } => (ErrorCode::ImportFailed, Value::Null),
        };
        Self::new(code, error.to_string()).with_details(details)
    }
}

impl From<KicadError> for SessionError {
    fn from(error: KicadError) -> Self {
        let (code, details) = match &error {
            KicadError::Unreadable { file, line, .. } => {
                (ErrorCode::KicadUnreadable, json!({ "file": file, "line": line }))
            }
            KicadError::Version { file, found } => (ErrorCode::KicadVersion, json!({ "file": file, "found": found })),
        };
        Self::new(code, error.to_string()).with_details(details)
    }
}

impl From<SaveError> for SessionError {
    fn from(error: SaveError) -> Self {
        let code = match error {
            SaveError::TooFar => ErrorCode::LimitReached,
            SaveError::Empty | SaveError::NotSettled => {
                tracing::error!(%error, "a project could not be written for KiCad");
                ErrorCode::Internal
            }
        };
        Self::new(code, error.to_string())
    }
}

impl From<ProjectError<StoreError>> for SessionError {
    fn from(error: ProjectError<StoreError>) -> Self {
        match error {
            ProjectError::Kicad(error) => error.into(),
            ProjectError::Files(error) => while_importing(error),
            ProjectError::Empty(_) => Self::new(ErrorCode::NotFound, error.to_string()),
        }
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
        let details = match &error {
            KernelError::RefLost { reference } | KernelError::RefAmbiguous { reference } => {
                json!({ "reference": reference })
            }
            _ => Value::Null,
        };
        Self::new(code, error.to_string()).with_details(details)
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
        StoreError::ForeignFiles { files, .. } => (ErrorCode::FileExists, json!({ "foreign": files })),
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
