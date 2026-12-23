//! Loops of joints, in whichever direction the joints point.

use std::collections::{BTreeMap, VecDeque};

use allsmith_doc_model::{InstanceId, Joint, JointId};

use crate::JointCycle;

type Links = BTreeMap<InstanceId, Vec<(JointId, InstanceId)>>;

/// Reports the first loop that the joints close, in order along the loop.
pub(crate) fn check(joints: &[Joint]) -> Result<(), JointCycle> {
    let mut links = Links::new();
    for joint in joints {
        let (parent, child) = (joint.parent.instance, joint.child.instance);
        if let Some(mut joints) = path(&links, child, parent) {
            joints.push(joint.id);
            return Err(JointCycle { joints });
        }
        links.entry(parent).or_default().push((joint.id, child));
        links.entry(child).or_default().push((joint.id, parent));
    }
    Ok(())
}

fn path(links: &Links, from: InstanceId, to: InstanceId) -> Option<Vec<JointId>> {
    let mut reached_by = BTreeMap::new();
    let mut waiting = VecDeque::from([from]);
    while let Some(at) = waiting.pop_front() {
        if at == to {
            return Some(walk_back(&reached_by, from, to));
        }
        for (joint, next) in links.get(&at).into_iter().flatten() {
            if *next != from && !reached_by.contains_key(next) {
                reached_by.insert(*next, (*joint, at));
                waiting.push_back(*next);
            }
        }
    }
    None
}

fn walk_back(
    reached_by: &BTreeMap<InstanceId, (JointId, InstanceId)>,
    from: InstanceId,
    to: InstanceId,
) -> Vec<JointId> {
    let mut joints = Vec::new();
    let mut at = to;
    while at != from
        && let Some((joint, before)) = reached_by.get(&at)
    {
        joints.push(*joint);
        at = *before;
    }
    joints.reverse();
    joints
}
