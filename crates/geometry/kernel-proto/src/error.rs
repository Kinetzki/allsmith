use allsmith_doc_model::{ShapeKind, ShapeRef};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Error)]
pub enum KernelError {
    /// The geometry is impossible with these inputs.
    #[error("{reason}")]
    Rejected { reason: String },
    #[error("the referenced {} no longer exists", noun(reference))]
    RefLost { reference: ShapeRef },
    #[error("the referenced {} now matches several shapes", noun(reference))]
    RefAmbiguous { reference: ShapeRef },
    /// The worker does not hold this state, usually because it restarted. Replay the features.
    #[error("the geometry worker does not hold the requested state")]
    UnknownState,
    #[error("the file could not be imported: {reason}")]
    ImportFailed { reason: String },
    #[error("the geometry worker crashed")]
    Crash,
    #[error("the geometry operation took too long")]
    Timeout,
    #[error("the geometry worker cannot be started: {reason}")]
    Unavailable { reason: String },
}

fn noun(reference: &ShapeRef) -> &'static str {
    match reference.kind {
        ShapeKind::Face => "face",
        ShapeKind::Edge => "edge",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_face_or_edge_is_named_in_plain_words() {
        let texts = [ShapeKind::Face, ShapeKind::Edge].map(|kind| {
            let reference = ShapeRef { kind, name: "side".into(), neighbors: vec![] };
            [KernelError::RefLost { reference: reference.clone() }, KernelError::RefAmbiguous { reference }]
                .map(|error| error.to_string())
        });
        let expected = [
            ["the referenced face no longer exists", "the referenced face now matches several shapes"],
            ["the referenced edge no longer exists", "the referenced edge now matches several shapes"],
        ];
        assert_eq!(texts, expected);
    }
}
