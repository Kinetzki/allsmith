//! Assembly positions, solved again only when something they depend on changed.

use std::{collections::BTreeMap, sync::Arc};

use allsmith_assembly_solver::{JointCycle, SolvedAssembly, solve};
use allsmith_doc_model::{Assembly, AssemblyId, Member, Project};
use allsmith_kernel_proto::Topology;

use crate::{
    AssemblyState,
    model::{Built, Model},
};

/// A loop that the change closes refuses it. One that was there before, from a file edited by
/// hand, does not block other work.
pub(crate) fn solve_changed(
    project: &Project,
    built: &Built,
    before: &Model,
) -> Result<BTreeMap<AssemblyId, Arc<AssemblyState>>, JointCycle> {
    let mut states = BTreeMap::new();
    for assembly in &project.assemblies {
        let old = before.project.assembly(assembly.id);
        let known = before.built.assemblies.get(&assembly.id);
        let state = match known.filter(|_| old == Some(assembly) && same_shapes(assembly, built, &before.built)) {
            Some(state) => Arc::clone(state),
            None => {
                let was_cyclic =
                    || old.is_some_and(|old| solve(old, &|member| shape_of(&before.built, member)).is_err());
                if let Err(cycle) = solve(assembly, &|member| shape_of(built, member))
                    && !was_cyclic()
                {
                    return Err(cycle);
                }
                Arc::new(state_of(project, assembly, built))
            }
        };
        states.insert(assembly.id, state);
    }
    Ok(states)
}

pub(crate) fn solve_all(project: &Project, built: &Built) -> BTreeMap<AssemblyId, Arc<AssemblyState>> {
    let solve = |assembly: &Assembly| (assembly.id, Arc::new(state_of(project, assembly, built)));
    project.assemblies.iter().map(solve).collect()
}

/// Opens each loop at its last joint, which is then reported as broken.
pub(crate) fn state_of(project: &Project, assembly: &Assembly, built: &Built) -> AssemblyState {
    let mut open = assembly.clone();
    let mut looping = BTreeMap::new();
    let SolvedAssembly { placements, mut broken_joints } = loop {
        let cycle = match solve(&open, &|member| shape_of(built, member)) {
            Ok(solved) => break solved,
            Err(cycle) => cycle,
        };
        let Some(last) = open.joints.iter().rposition(|joint| cycle.joints.contains(&joint.id)) else {
            break SolvedAssembly::default();
        };
        looping.insert(open.joints.remove(last).id, cycle.to_string());
    };
    broken_joints.extend(looping);
    let missing = assembly.instances.iter().filter(|instance| project.name_of(instance.member).is_none());
    let missing_parts = missing.map(|instance| instance.id).collect();
    let without_body = assembly.instances.iter().filter_map(|instance| {
        let Member::Board(board) = instance.member else { return None };
        let reason = built.solids.get(&board)?.as_ref().err()?;
        Some((instance.id, reason.clone()))
    });
    AssemblyState { placements, broken_joints, missing_parts, without_body: without_body.collect() }
}

pub(crate) fn shape_of(built: &Built, member: Member) -> Result<&Topology, String> {
    match member {
        Member::Part(part) => match built.parts.get(&part) {
            Some(built) => Ok(&built.topology),
            None => Err("the part was deleted".to_owned()),
        },
        Member::Board(board) => match built.solids.get(&board) {
            Some(Ok(solid)) => Ok(&solid.plate.topology),
            Some(Err(reason)) => Err(reason.clone()),
            None => Err("the board was deleted".to_owned()),
        },
    }
}

/// Components do not matter, because joints sit on the plate of a board.
fn same_shapes(assembly: &Assembly, now: &Built, before: &Built) -> bool {
    let is_same = |member: Member| match member {
        Member::Part(part) => match (now.parts.get(&part), before.parts.get(&part)) {
            (Some(now), Some(before)) => Arc::ptr_eq(now, before),
            (now, before) => now.is_none() && before.is_none(),
        },
        Member::Board(board) => match (now.solids.get(&board), before.solids.get(&board)) {
            (Some(Ok(now)), Some(Ok(before))) => Arc::ptr_eq(&now.plate, &before.plate),
            (Some(Err(now)), Some(Err(before))) => now == before,
            (now, before) => now.is_none() && before.is_none(),
        },
    };
    assembly.instances.iter().all(|instance| is_same(instance.member))
}
