//! Where else an instance can be held in the same way (A757).

use std::collections::BTreeMap;

use allsmith_doc_model::{Assembly, Instance, InstanceId, Joint, JointFrame, ShapeRef, Transform};
use allsmith_kernel_proto::Topology;

use crate::{
    ShapeOf,
    frame::frame,
    place::{Place, is_level, is_parallel, is_same_round_place},
    placing::seen_from_parent,
    pose::Pose,
};

/// The other places of a part that are like this one: round, with the same radius and direction, at the same level and
/// as large. The last one keeps rounded corners out. Two halves of a hole are one place.
pub fn equal_places(shape: &ShapeRef, topology: &Topology) -> Result<Vec<ShapeRef>, String> {
    let first = Place::find(shape, topology)?;
    if first.radius().is_none() {
        return Err("it is not round".to_owned());
    }
    let is_like_the_first = |place: &Place<'_>| {
        place.is_same_kind(&first)
            && place.has_same_radius(&first)
            && place.is_as_large(&first)
            && is_parallel(place.frame, first.frame)
            && is_level(place.frame, first.frame)
    };
    let mut found = vec![first];
    for place in Place::all(topology).filter(is_like_the_first) {
        if !found.iter().any(|known| is_same_round_place(known.frame, place.frame)) {
            found.push(place);
        }
    }
    Ok(found[1..].iter().map(|place| place.reference().clone()).collect())
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Places {
    /// With where one more instance would stand.
    pub free: Vec<(JointFrame, Transform)>,
    /// The instances of the same part or board that are at the others.
    pub taken: Vec<InstanceId>,
}

/// Tells at which of `places` there is room for one more of `instance`, held as `joint` holds it now. `placements` say
/// where everything stands.
pub fn sort_places(
    assembly: &Assembly,
    placements: &BTreeMap<InstanceId, Transform>,
    (instance, joint): (&Instance, &Joint),
    places: &[JointFrame],
    shape_of: ShapeOf<'_, '_>,
) -> Result<Places, String> {
    let members: BTreeMap<_, _> = assembly.instances.iter().map(|instance| (instance.id, instance.member)).collect();
    let frame_at = |side: &JointFrame| {
        let member = *members.get(&side.instance).ok_or("the instance was deleted")?;
        frame(&side.at, || shape_of(member))
    };
    let is_child = joint.child.instance == instance.id;
    let grip = frame_at(if is_child { &joint.child } else { &joint.parent })?;
    let is_alike = |id: &InstanceId| members.get(id) == Some(&instance.member);
    let held = |(own, other): (&JointFrame, &JointFrame)| {
        let is_meant = is_alike(&own.instance);
        is_meant.then(|| Some((own.instance, other.instance, frame_at(other).ok()?))).flatten()
    };
    let joints =
        assembly.joints.iter().flat_map(|known| [(&known.child, &known.parent), (&known.parent, &known.child)]);
    let held: Vec<_> = joints.filter_map(held).collect();
    let grips: Vec<(InstanceId, Pose)> =
        placements.iter().filter(|(id, _)| is_alike(id)).map(|(id, stand)| (*id, Pose::from(stand) * grip)).collect();

    let mut sorted = Places::default();
    let mut filled: Vec<Pose> = Vec::new();
    for place in places {
        let at = frame_at(place)?;
        let step =
            if is_child { seen_from_parent(joint, at, grip) } else { seen_from_parent(joint, grip, at).inverse() };
        let pose = Pose::from(placements.get(&place.instance).ok_or("the instance was deleted")?) * step;
        let gripped = pose * grip;
        let is_here = |known: Pose| is_same_round_place(known, gripped);
        if filled.iter().any(|known| is_here(*known)) {
            continue;
        }
        let holds = held.iter().find(|(_, holder, there)| *holder == place.instance && is_same_round_place(*there, at));
        let stands = grips.iter().find(|(_, known)| is_here(*known));
        match holds.map(|(id, ..)| *id).or(stands.map(|(id, _)| *id)) {
            Some(there) => sorted.taken.push(there),
            None => {
                filled.push(gripped);
                sorted.free.push((place.clone(), pose.into()));
            }
        }
    }
    Ok(sorted)
}
