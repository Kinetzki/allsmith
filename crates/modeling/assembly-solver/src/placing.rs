//! Walks along the joints and places one instance after the other.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use allsmith_doc_model::{Assembly, InstanceId, Joint, JointFrame, JointId, Member};

use crate::{ShapeOf, SolvedAssembly, frame::frame, motion::motion, pose::Pose};

/// Leads from an instance to `to`, whose position is then `step` seen from the first one.
struct Link {
    joint: JointId,
    to: InstanceId,
    step: Pose,
}

/// Expects joints that form no loops.
pub(crate) fn place(assembly: &Assembly, shape_of: ShapeOf<'_, '_>) -> SolvedAssembly {
    let members: BTreeMap<_, _> = assembly.instances.iter().map(|instance| (instance.id, instance.member)).collect();
    let mut broken = BTreeMap::new();
    let mut links: BTreeMap<InstanceId, Vec<Link>> = BTreeMap::new();
    let mut children = BTreeSet::new();
    for joint in &assembly.joints {
        match relation(joint, &members, shape_of) {
            Ok(step) => {
                let (parent, child) = (joint.parent.instance, joint.child.instance);
                links.entry(parent).or_default().push(Link { joint: joint.id, to: child, step });
                links.entry(child).or_default().push(Link { joint: joint.id, to: parent, step: step.inverse() });
                children.insert(child);
            }
            Err(reason) => {
                broken.insert(joint.id, reason);
            }
        }
    }

    let mut walk = Walk { links, placed: BTreeMap::new(), waiting: VecDeque::new(), broken };
    let grounded = assembly.instances.iter().filter(|instance| instance.grounded);
    grounded.for_each(|instance| walk.start_at(instance.id, Pose::from(&instance.placement)));
    walk.run();
    // Joints without loops leave at least one instance in every group that is nobody's child.
    for instance in assembly.instances.iter().filter(|instance| !children.contains(&instance.id)) {
        walk.start_at(instance.id, Pose::from(&instance.placement));
        walk.run();
    }

    let placements = assembly.instances.iter().filter_map(|instance| {
        let (pose, moved_by) = walk.placed.get(&instance.id)?;
        Some((instance.id, if moved_by.is_some() { (*pose).into() } else { instance.placement }))
    });
    SolvedAssembly { placements: placements.collect(), broken_joints: walk.broken }
}

/// The child's position as seen from the parent.
fn relation(joint: &Joint, members: &BTreeMap<InstanceId, Member>, shape_of: ShapeOf<'_, '_>) -> Result<Pose, String> {
    let frame = |side: &JointFrame| {
        let member = *members.get(&side.instance).ok_or("the instance was deleted")?;
        frame(&side.at, || shape_of(member))
    };
    let parent = frame(&joint.parent).map_err(|reason| format!("parent side: {reason}"))?;
    let child = frame(&joint.child).map_err(|reason| format!("child side: {reason}"))?;
    Ok(seen_from_parent(joint, parent, child))
}

/// The child's position for these frames of the two sides.
pub(crate) fn seen_from_parent(joint: &Joint, parent: Pose, child: Pose) -> Pose {
    parent * motion(joint, child) * child.inverse()
}

struct Walk {
    links: BTreeMap<InstanceId, Vec<Link>>,
    /// Each position, with the joint that led there.
    placed: BTreeMap<InstanceId, (Pose, Option<JointId>)>,
    waiting: VecDeque<InstanceId>,
    broken: BTreeMap<JointId, String>,
}

impl Walk {
    fn start_at(&mut self, id: InstanceId, pose: Pose) {
        if self.placed.contains_key(&id) {
            return;
        }
        self.placed.insert(id, (pose, None));
        self.waiting.push_back(id);
    }

    fn run(&mut self) {
        while let Some(at) = self.waiting.pop_front() {
            let Some((pose, came_by)) = self.placed.get(&at).copied() else { continue };
            for link in self.links.get(&at).into_iter().flatten().filter(|link| Some(link.joint) != came_by) {
                if let Some((_, moved_by)) = self.placed.get(&link.to) {
                    if *moved_by != Some(link.joint) {
                        self.broken.insert(link.joint, "both of its parts are already held in place".to_owned());
                    }
                    continue;
                }
                self.placed.insert(link.to, (pose * link.step, Some(link.joint)));
                self.waiting.push_back(link.to);
            }
        }
    }
}
