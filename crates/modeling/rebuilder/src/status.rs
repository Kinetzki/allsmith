use std::{collections::BTreeMap, sync::Arc};

use allsmith_doc_model::{BodyId, EntityId, FeatureId, Point2};
use allsmith_kernel_proto::{SketchPlane, StateId, Topology};
use allsmith_mesh_data::SceneShape;
use serde::Serialize;
use ts_rs::TS;

use crate::fingerprint::Fingerprint;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[ts(export)]
pub enum FailureCode {
    BuildFailed,
    SketchConflict,
    RefLost,
    RefAmbiguous,
    ImportFailed,
    KernelCrash,
    KernelTimeout,
    KernelUnavailable,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct FeatureFailure {
    pub feature: FeatureId,
    pub code: FailureCode,
    pub message: String,
    /// Conflicting constraints, lost references and similar specifics.
    #[ts(type = "unknown")]
    pub details: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum FeatureStatus {
    Ok {
        /// Sketch entities that can still move. Empty for other features.
        under_constrained: Vec<EntityId>,
        /// What the user should know although the feature was built.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        remark: Option<String>,
    },
    Failed {
        code: FailureCode,
        message: String,
    },
    /// Not attempted because it depends on a broken feature.
    Skipped {
        blocked_by: FeatureId,
    },
    /// Not attempted because this feature, or another one that it needs, is switched off. That is no problem (D145).
    Off {
        because_of: FeatureId,
    },
}

/// One body of a part as it looks.
#[derive(Debug, Clone, PartialEq)]
pub struct ShownBody {
    pub body: BodyId,
    pub shape: Arc<SceneShape>,
}

/// The current geometry of a part: everything that could be built.
#[derive(Debug, Clone, Default)]
pub struct BuiltPart {
    pub statuses: BTreeMap<FeatureId, FeatureStatus>,
    /// The kernel state after each feature that built, for reuse by the next rebuild.
    pub states: BTreeMap<FeatureId, StateId>,
    /// `None` while the part has no geometry.
    pub final_state: Option<StateId>,
    pub bodies: Arc<Vec<ShownBody>>,
    pub topology: Arc<Topology>,
    /// Solved sketch points, and circle radii under the circle's id.
    pub sketch_points: BTreeMap<FeatureId, BTreeMap<EntityId, Point2>>,
    pub sketch_radii: BTreeMap<FeatureId, BTreeMap<EntityId, f64>>,
    /// Where each sketch that built lies.
    pub sketch_planes: BTreeMap<FeatureId, SketchPlane>,
    /// Curves that can no longer follow the edges they were taken from.
    pub strays: BTreeMap<FeatureId, Vec<EntityId>>,
    /// The details behind every `Failed` status.
    pub failures: BTreeMap<FeatureId, FeatureFailure>,
    pub reuse: ReuseKeys,
}

/// What a sketch was solved from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SolvedFrom {
    pub drawn: Fingerprint,
    /// The body whose edges the sketch follows, if it follows any.
    pub body: Option<StateId>,
}

/// What the results were made from, so that the next rebuild can tell which of them still hold.
#[derive(Debug, Clone, Default)]
pub struct ReuseKeys {
    pub(crate) sketches: BTreeMap<FeatureId, SolvedFrom>,
    /// The state that each failed feature would have had.
    pub(crate) attempts: BTreeMap<FeatureId, StateId>,
    /// The state that bodies and topology show, even when it holds none.
    pub(crate) shown: Option<StateId>,
}
