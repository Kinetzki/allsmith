//! Assembly positions, solved again only when something they depend on changed.

use std::{collections::BTreeMap, sync::Arc};

use allsmith_assembly_solver::{JointCycle, SolvedAssembly, solve};
use allsmith_doc_model::{Assembly, AssemblyId, PartId, Project};
use allsmith_kernel_proto::Topology;
use allsmith_rebuilder::BuiltPart;

use crate::{AssemblyState, model::Model};

type Parts = BTreeMap<PartId, Arc<BuiltPart>>;

/// A loop that the change closes refuses it. One that was there before, from a file edited by
/// hand, does not block other work.
pub(crate) fn solve_changed(
    project: &Project,
    parts: &Parts,
    before: &Model,
) -> Result<BTreeMap<AssemblyId, Arc<AssemblyState>>, JointCycle> {
    let mut states = BTreeMap::new();
    for assembly in &project.assemblies {
        let old = before.project.assembly(assembly.id);
        let known = before.built.assemblies.get(&assembly.id);
        let state = match known.filter(|_| old == Some(assembly) && same_parts(assembly, parts, &before.built.parts)) {
            Some(state) => Arc::clone(state),
            None => {
                let was_cyclic = || old.is_some_and(|old| solve(old, &topologies(old, &before.built.parts)).is_err());
                if let Err(cycle) = solve(assembly, &topologies(assembly, parts))
                    && !was_cyclic()
                {
                    return Err(cycle);
                }
                Arc::new(state_of(project, assembly, parts))
            }
        };
        states.insert(assembly.id, state);
    }
    Ok(states)
}

pub(crate) fn solve_all(project: &Project, parts: &Parts) -> BTreeMap<AssemblyId, Arc<AssemblyState>> {
    let solve = |assembly: &Assembly| (assembly.id, Arc::new(state_of(project, assembly, parts)));
    project.assemblies.iter().map(solve).collect()
}

/// Opens each loop at its last joint, which is then reported as broken.
fn state_of(project: &Project, assembly: &Assembly, parts: &Parts) -> AssemblyState {
    let topologies = topologies(assembly, parts);
    let mut open = assembly.clone();
    let mut looping = BTreeMap::new();
    let SolvedAssembly { placements, mut broken_joints } = loop {
        let cycle = match solve(&open, &topologies) {
            Ok(solved) => break solved,
            Err(cycle) => cycle,
        };
        let Some(last) = open.joints.iter().rposition(|joint| cycle.joints.contains(&joint.id)) else {
            break SolvedAssembly::default();
        };
        looping.insert(open.joints.remove(last).id, cycle.to_string());
    };
    broken_joints.extend(looping);
    let missing = assembly.instances.iter().filter(|instance| project.part(instance.part).is_none());
    AssemblyState { placements, broken_joints, missing_parts: missing.map(|instance| instance.id).collect() }
}

fn topologies<'a>(assembly: &Assembly, parts: &'a Parts) -> BTreeMap<PartId, &'a Topology> {
    let used = assembly.instances.iter().map(|instance| instance.part);
    used.filter_map(|id| Some((id, &*parts.get(&id)?.topology))).collect()
}

fn same_parts(assembly: &Assembly, now: &Parts, before: &Parts) -> bool {
    assembly.instances.iter().all(|instance| match (now.get(&instance.part), before.get(&instance.part)) {
        (Some(now), Some(before)) => Arc::ptr_eq(now, before),
        (now, before) => now.is_none() && before.is_none(),
    })
}
