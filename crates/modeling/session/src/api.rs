//! The data that goes in and out of a session.

use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

use allsmith_doc_model::{
    AssemblyId, BodyId, Command, DrawingId, EntityId, FeatureId, InstanceId, JointId, ModelRef, PartId, Point2,
    Project, Transform,
};
use allsmith_kernel_proto::SketchPlane;
use allsmith_rebuilder::{FeatureFailure, FeatureStatus};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Actor {
    User,
    Agent,
}

/// Decides when changes reach the disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostMode {
    /// Changes stay unsaved, and journaled, until `save`.
    App,
    /// Every successful change is saved before it is reported.
    Headless,
}

#[derive(Debug, Clone)]
pub struct ChangeRequest {
    pub actor: Actor,
    /// The revision the caller last read. Required for agents.
    pub base_revision: Option<u64>,
    /// All apply, or none do.
    pub commands: Vec<Command>,
    /// Shown in the undo history. Derived from the commands when left out.
    pub label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ChangeOutcome {
    #[ts(type = "number")]
    pub revision: u64,
    pub changed: Vec<ChangedItem>,
    /// Every feature that is broken after this change, including earlier breakage.
    pub failures: Vec<FeatureFailure>,
    pub skipped: Vec<FeatureId>,
    pub warnings: Vec<Warning>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, TS)]
#[serde(tag = "type", content = "id", rename_all = "snake_case")]
#[ts(export)]
pub enum ChangedItem {
    Project,
    Part(PartId),
    Assembly(AssemblyId),
    Drawing(DrawingId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[ts(export)]
pub enum Warning {
    /// The change applied, but unsaved work could not be journaled.
    RecoveryUnavailable,
}

/// Unsaved work that an earlier run left behind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "desktop/")]
pub enum Recovery {
    None,
    /// To be restored or discarded before anything else changes.
    Available,
    /// It cannot be read. Work goes on without a journal, and only the user may discard it.
    Damaged,
}

/// What to do with the unsaved work that an earlier run left behind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "desktop/")]
pub enum RecoveryAnswer {
    Discard,
    /// Fails when another program changed project files since the work was recorded.
    Restore,
    /// Restores even then. A file that the work touched takes its version, all others stay as they are on disk.
    RestoreOverChanges,
}

/// A consistent, immutable view of the project at one revision.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct Snapshot {
    #[ts(type = "number")]
    pub revision: u64,
    pub dirty: bool,
    /// Some of the unsaved work could not be journaled, so a crash would lose it.
    pub unprotected: bool,
    pub project: Arc<Project>,
    pub parts: BTreeMap<PartId, PartState>,
    pub assemblies: BTreeMap<AssemblyId, AssemblyState>,
    /// Labels of the steps that undo and redo would affect.
    pub undo: Option<HistoryStep>,
    pub redo: Option<HistoryStep>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct HistoryStep {
    pub label: String,
    pub actor: Actor,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct PartState {
    pub features: BTreeMap<FeatureId, FeatureStatus>,
    pub bodies: Vec<BodyId>,
    /// Solved positions, which can differ from the drawn ones in the document.
    pub sketch_points: BTreeMap<FeatureId, BTreeMap<EntityId, Point2>>,
    pub sketch_radii: BTreeMap<FeatureId, BTreeMap<EntityId, f64>>,
    /// Where each sketch that built lies. A sketch on a face stays where the face was at that
    /// step, whatever later steps do to it.
    pub sketch_planes: BTreeMap<FeatureId, SketchPlane>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct AssemblyState {
    pub placements: BTreeMap<InstanceId, Transform>,
    pub broken_joints: BTreeMap<JointId, String>,
    /// Instances whose part was deleted.
    pub missing_parts: Vec<InstanceId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema, TS)]
#[ts(export)]
pub struct Interference {
    pub a: InstanceId,
    pub b: InstanceId,
    /// Cubic millimetres.
    pub volume: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema, TS)]
#[ts(export)]
pub struct BomRow {
    pub part: PartId,
    pub name: String,
    pub quantity: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ExportFormat {
    Step,
    Stl,
    Pdf,
    Dxf,
}

/// STEP and STL take a model, PDF and DXF a drawing.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", content = "id", rename_all = "snake_case")]
#[ts(export)]
pub enum ExportTarget {
    Model(ModelRef),
    Drawing(DrawingId),
}

#[derive(Debug, Clone)]
pub struct ExportRequest {
    /// Agents may write only inside the project folder.
    pub actor: Actor,
    pub target: ExportTarget,
    pub format: ExportFormat,
    pub path: PathBuf,
    pub overwrite: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum SessionEvent {
    Changed {
        #[ts(type = "number")]
        revision: u64,
        actor: Actor,
        label: String,
        changed: Vec<ChangedItem>,
    },
    Saved {
        #[ts(type = "number")]
        revision: u64,
    },
    /// Edits by others wait while a transaction runs.
    TransactionStarted {
        actor: Actor,
        label: String,
    },
    TransactionEnded,
}
