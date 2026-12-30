//! Turns assembly joints into positions.

mod cycle;
mod exchange;
mod frame;
mod motion;
mod place;
mod placing;
mod pose;
mod repeat;

use std::collections::BTreeMap;

use allsmith_doc_model::{Assembly, InstanceId, JointId, Member, Transform};
use allsmith_kernel_proto::Topology;
use thiserror::Error;

pub use exchange::{CarriedOver, carry_over, displaced};
pub use frame::axis;
pub use repeat::{Places, equal_places, sort_places};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SolvedAssembly {
    pub placements: BTreeMap<InstanceId, Transform>,
    /// Joints that could not be applied, with the reason. Their child keeps its own placement.
    pub broken_joints: BTreeMap<JointId, String>,
}

#[derive(Debug, Clone, PartialEq, Error)]
#[error("these joints form a closed loop")]
pub struct JointCycle {
    pub joints: Vec<JointId>,
}

/// Gives the current shape of a part or of a board's plate, or says why it has none.
pub type ShapeOf<'f, 'a> = &'f dyn Fn(Member) -> Result<&'a Topology, String>;

/// Grounded instances stay where they are, and joints move everything connected to them. In a
/// group without a grounded instance, the first one that is nobody's child stays instead.
pub fn solve(assembly: &Assembly, shape_of: ShapeOf<'_, '_>) -> Result<SolvedAssembly, JointCycle> {
    cycle::check(&assembly.joints)?;
    Ok(placing::place(assembly, shape_of))
}
