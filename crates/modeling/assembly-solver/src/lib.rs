//! Turns assembly joints into part positions.

mod cycle;
mod frame;
mod motion;
mod placing;
mod pose;

use std::collections::BTreeMap;

use allsmith_doc_model::{Assembly, InstanceId, JointId, PartId, Transform};
use allsmith_kernel_proto::Topology;
use thiserror::Error;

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

/// `topology` holds the current shape of every part that built.
///
/// Grounded instances stay where they are, and joints move everything connected to them. In a
/// group without a grounded instance, the first one that is nobody's child stays instead.
pub fn solve(assembly: &Assembly, topology: &BTreeMap<PartId, &Topology>) -> Result<SolvedAssembly, JointCycle> {
    cycle::check(&assembly.joints)?;
    Ok(placing::place(assembly, topology))
}
