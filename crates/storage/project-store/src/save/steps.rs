//! What one save does to the project folder, as kept in its marker file.

use serde::{Deserialize, Serialize};

use crate::{digest::Digest, layout};

/// The digests tell the versions of this program from those that another one writes meanwhile. A step without
/// any removes the journal, which no other program writes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub path: String,
    /// `None` when the save adds the file.
    pub before: Option<Digest>,
    /// `None` when the save removes the file.
    pub after: Option<Digest>,
}

#[derive(Debug)]
pub struct Change<'a> {
    pub step: Step,
    /// `None` for a removal.
    pub content: Option<&'a str>,
}

impl Change<'_> {
    pub fn remove_journal() -> Self {
        Self { step: Step { path: layout::JOURNAL_FILE.to_owned(), before: None, after: None }, content: None }
    }
}

pub fn encode(steps: &[Step]) -> serde_json::Result<Vec<u8>> {
    serde_json::to_vec(steps)
}

/// A project can come from anyone, so its marker may hold only steps that a save makes.
pub fn decode(bytes: &[u8]) -> Result<Vec<Step>, String> {
    let steps: Vec<Step> = serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
    match steps.iter().find(|step| !is_allowed(step)) {
        Some(step) => Err(format!("it holds a step for {:?} that no save makes", step.path)),
        None => Ok(steps),
    }
}

fn is_allowed(step: &Step) -> bool {
    let has_digest = step.before.is_some() || step.after.is_some();
    if step.path == layout::JOURNAL_FILE { !has_digest } else { has_digest && layout::is_document_path(&step.path) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIGEST: Option<Digest> = Some([7; 32]);

    fn marker(path: &str, before: Option<Digest>, after: Option<Digest>) -> Vec<u8> {
        encode(&[Step { path: path.to_owned(), before, after }]).expect("encodes")
    }

    #[test]
    fn a_marker_comes_back_unchanged() {
        let steps = vec![
            Step { path: "project.json".into(), before: DIGEST, after: Some([8; 32]) },
            Step { path: "parts/0f8fad5b-d9cb-469f-a165-70867728950e.json".into(), before: None, after: DIGEST },
            Step { path: "drawings/0f8fad5b-d9cb-469f-a165-70867728950e.json".into(), before: DIGEST, after: None },
            Change::remove_journal().step,
        ];
        assert_eq!(decode(&encode(&steps).expect("encodes")), Ok(steps));
    }

    #[test]
    fn a_marker_cannot_hold_other_steps() {
        for path in ["../project.json", "C:/Windows/win.ini", "parts/x.json", ".allsmith/lock", "export.step"] {
            for (before, after) in [(DIGEST, None), (None, DIGEST), (None, None)] {
                assert!(decode(&marker(path, before, after)).is_err(), "{path}");
            }
        }
        assert!(decode(&marker(".allsmith/journal", None, DIGEST)).is_err());
        assert!(decode(&marker("project.json", None, None)).is_err());
        assert!(decode(b"").is_err());
    }
}
