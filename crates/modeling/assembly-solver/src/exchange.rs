//! What happens to joints when an instance gets another part (D153).

use std::collections::BTreeMap;

use allsmith_doc_model::{Assembly, FrameRef, InstanceId, Joint, JointFrame, JointId, ShapeKind, ShapeRef, Transform};
use allsmith_kernel_proto::Topology;

use crate::{
    place::{Place, is_same_place},
    pose::Pose,
};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CarriedOver {
    /// Those that go over, with the faces and edges of the new part.
    pub joints: Vec<Joint>,
    /// The others, with the reason.
    pub lost: Vec<(JointId, String)>,
}

/// Of the joints of an instance, those go over that find exactly one face or edge of the new part where they had one.
/// Without `old`, as after its part was deleted, nobody knows any more where that was.
pub fn carry_over(assembly: &Assembly, instance: InstanceId, old: Option<&Topology>, new: &Topology) -> CarriedOver {
    let side = |side: &JointFrame| -> Result<JointFrame, String> {
        let FrameRef::Shape { shape } = &side.at else { return Ok(side.clone()) };
        if side.instance != instance {
            return Ok(side.clone());
        }
        Ok(JointFrame { instance, at: FrameRef::Shape { shape: shape_there(shape, old, new)? } })
    };
    let over = |joint: &Joint| -> Result<Joint, String> {
        Ok(Joint { parent: side(&joint.parent)?, child: side(&joint.child)?, ..joint.clone() })
    };
    let is_its_own = |joint: &&Joint| joint.parent.instance == instance || joint.child.instance == instance;
    let mut carried = CarriedOver::default();
    for joint in assembly.joints.iter().filter(is_its_own) {
        match over(joint) {
            Ok(joint) => carried.joints.push(joint),
            Err(reason) => carried.lost.push((joint.id, reason)),
        }
    }
    carried
}

fn shape_there(shape: &ShapeRef, old: Option<&Topology>, new: &Topology) -> Result<ShapeRef, String> {
    let held = old.and_then(|old| Place::find(shape, old).ok()).ok_or("it was broken before")?;
    let is_there = |place: &Place<'_>| place.is_same_kind(&held) && is_same_place(place.frame, held.frame);
    let mut there: Vec<_> = Place::all(new).filter(is_there).collect();
    // The two rims of a ring have the same middle. The one that is as large as before is meant.
    if there.iter().any(|place| place.has_same_radius(&held)) {
        there.retain(|place| place.has_same_radius(&held));
    }
    if there.iter().any(|place| place.is_as_large(&held)) {
        there.retain(|place| place.is_as_large(&held));
    }
    let kind = match shape.kind {
        ShapeKind::Face => "face",
        ShapeKind::Edge => "edge",
    };
    match there[..] {
        [only] => Ok(only.reference().clone()),
        [] => Err(format!("the new part has no such {kind} there")),
        _ => Err(format!("the new part has {} such {kind}s there, and only one can be meant", there.len())),
    }
}

/// The instances that stand somewhere else afterwards, with where they stood.
pub fn displaced(
    before: &BTreeMap<InstanceId, Transform>,
    after: &BTreeMap<InstanceId, Transform>,
) -> Vec<(InstanceId, Transform)> {
    let has_moved = |(instance, stood): &(&InstanceId, &Transform)| {
        after.get(instance).is_some_and(|stands| !is_same_place(Pose::from(*stood), Pose::from(stands)))
    };
    before.iter().filter(has_moved).map(|(instance, stood)| (*instance, *stood)).collect()
}
