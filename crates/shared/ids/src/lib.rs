//! The ids of everything a project holds.

use std::str::FromStr;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

macro_rules! ids {
    ($($name:ident),+ $(,)?) => {$(
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema, TS)]
        #[serde(transparent)]
        #[ts(export, type = "string")]
        pub struct $name(pub Uuid);

        impl $name {
            #[allow(clippy::new_without_default)]
            pub fn new() -> Self {
                Self(Uuid::new_v4())
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.0.fmt(f)
            }
        }

        impl FromStr for $name {
            type Err = uuid::Error;

            fn from_str(text: &str) -> Result<Self, uuid::Error> {
                text.parse().map(Self)
            }
        }
    )+};
}

ids!(PartId, FeatureId, EntityId, ConstraintId, AssemblyId, InstanceId, JointId);

ids!(DrawingId, ViewId, DimensionId, NoteId);

ids!(CircuitId, PageId, ComponentId, WireId, LabelId, SupplyId, SymbolId, SimulationModelId, TestSetupId);

// `MarkId` belongs to a text or a drawn shape on a page or board.
ids!(BoardId, FootprintId, LooseId, TrackId, ViaId, AreaId, MarkId);

// Of what the automatic router does for a board, or the simulator for a circuit. No project holds it.
ids!(JobId);
