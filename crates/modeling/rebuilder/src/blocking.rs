//! Whether a feature's inputs are there.

use std::collections::BTreeMap;

use allsmith_doc_model::{Feature, FeatureId, needs};
use serde_json::json;

use crate::{
    failure::failed,
    status::{FailureCode, FeatureFailure, FeatureStatus},
};

pub(crate) enum Inputs {
    Present,
    /// The feature that is switched off: this one, or another one that it needs.
    Off(FeatureId),
    /// The failed feature at the root of the trouble.
    BlockedBy(FeatureId),
    Deleted(FeatureFailure),
}

/// Looks at the feature at `index`. `statuses` covers every feature before it.
pub(crate) fn inputs(features: &[Feature], index: usize, statuses: &BTreeMap<FeatureId, FeatureStatus>) -> Inputs {
    let feature = &features[index];
    if feature.off {
        return Inputs::Off(feature.id);
    }
    let needed = needs(features, index);
    let off = needed.iter().find_map(|id| match statuses.get(id) {
        Some(FeatureStatus::Off { because_of }) => Some(*because_of),
        _ => None,
    });
    if let Some(because_of) = off {
        return Inputs::Off(because_of);
    }
    for id in needed {
        match statuses.get(&id) {
            Some(FeatureStatus::Ok { .. } | FeatureStatus::Off { .. }) => {}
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
