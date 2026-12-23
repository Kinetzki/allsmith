//! Whether a feature's inputs are there.

use std::collections::BTreeMap;

use allsmith_doc_model::{BodyOperation, Feature, FeatureId, FeatureKind, creates_bodies};
use serde_json::json;

use crate::{
    failure::failed,
    status::{FailureCode, FeatureFailure, FeatureStatus},
};

pub(crate) enum Inputs {
    Present,
    /// The failed feature at the root of the trouble.
    BlockedBy(FeatureId),
    Deleted(FeatureFailure),
}

/// Looks at the feature at `index`. `statuses` covers every feature before it.
pub(crate) fn inputs(features: &[Feature], index: usize, statuses: &BTreeMap<FeatureId, FeatureStatus>) -> Inputs {
    let (earlier, feature) = (&features[..index], &features[index]);
    let mut needed = feature.kind.references();
    if takes_latest_body(&feature.kind) {
        needed.extend(behind_latest_body(earlier));
    }
    for id in needed {
        match statuses.get(&id) {
            Some(FeatureStatus::Ok { .. }) => {}
            Some(FeatureStatus::Failed { .. }) => return Inputs::BlockedBy(id),
            Some(FeatureStatus::Skipped { blocked_by }) => return Inputs::BlockedBy(*blocked_by),
            None => {
                let failure = failed(feature.id, FailureCode::RefLost, "a feature it uses was deleted");
                return Inputs::Deleted(FeatureFailure { details: json!({ "missing_feature": id }), ..failure });
            }
        }
    }
    Inputs::Present
}

/// Without a named target the worker takes the latest body that is left. Patterns and mirrors
/// work on the body that their source found.
fn takes_latest_body(kind: &FeatureKind) -> bool {
    match kind {
        FeatureKind::Extrude { operation, .. }
        | FeatureKind::Revolve { operation, .. }
        | FeatureKind::Sweep { operation, .. }
        | FeatureKind::Loft { operation, .. } => *operation != BodyOperation::NewBody && operation.target().is_none(),
        FeatureKind::Hole { target, .. } => target.is_none(),
        _ => false,
    }
}

/// The features that decide which body is the latest. If one of them failed, another body would
/// be changed by mistake.
///
/// Only the worker knows how many bodies a feature makes, so one that lost any of them to a
/// boolean counts as used up.
fn behind_latest_body(earlier: &[Feature]) -> Vec<FeatureId> {
    let mut needed = Vec::new();
    let mut used_by = BTreeMap::<FeatureId, Vec<FeatureId>>::new();
    for feature in earlier.iter().rev() {
        if let FeatureKind::Boolean { tools, .. } = &feature.kind {
            for tool in tools {
                used_by.entry(tool.feature).or_default().push(feature.id);
            }
        } else if creates_bodies(earlier, &feature.kind) {
            let Some(booleans) = used_by.remove(&feature.id) else {
                needed.push(feature.id);
                break;
            };
            needed.extend(booleans);
        }
    }
    needed
}
