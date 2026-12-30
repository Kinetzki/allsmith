//! Content hashes that decide what can be reused.

use allsmith_doc_model::{Feature, Sketch};
use allsmith_kernel_proto::StateId;
use serde::Serialize;
use sha2::{Digest, Sha256};

pub(crate) type Fingerprint = [u8; 32];

/// The text of a formula is left out, since only what it gives can change the result.
pub(crate) fn of_sketch(drawn: &Sketch) -> Fingerprint {
    let rules: Vec<_> = drawn.constraints.iter().map(|constraint| (constraint.id, &constraint.rule)).collect();
    hash(&[], &(&drawn.plane, &drawn.entities, rules))
}

/// `feature` is what the worker receives. Its name is left out, so renaming rebuilds nothing.
pub(crate) fn next_state(previous: Option<StateId>, feature: &Feature) -> StateId {
    let previous = previous.map_or([0; 32], |state| state.0);
    StateId(hash(&previous, &(feature.id, &feature.kind)))
}

fn hash(prefix: &[u8], content: &impl Serialize) -> Fingerprint {
    let mut hasher = Sha256::new();
    hasher.update(prefix);
    let json = serde_json::to_vec(content).expect("documents have string keys only");
    hasher.update(json);
    hasher.finalize().into()
}
