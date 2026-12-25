//! Checks on instances and joints.

use super::{
    links::Links,
    values::{Check, Within, coordinate, ensure, finite, optional_name, shape_ref, transform, unique_ids},
};
use crate::{
    Assembly, FrameRef, Instance, Joint, JointFrame, JointMotion, Member, Project, ShapeKind, ShapeRef, lookup,
};

pub(crate) fn assembly(project: &Project, assembly: &Assembly, links: Links) -> Check {
    unique_ids("instances", &assembly.instances)?;
    unique_ids("joints", &assembly.joints)?;
    for (index, item) in assembly.instances.iter().enumerate() {
        instance(project, item, links).within_item("instances", index)?;
    }
    for (index, item) in assembly.joints.iter().enumerate() {
        joint(project, assembly, item, links).within_item("joints", index)?;
    }
    Ok(())
}

pub(crate) fn instance(project: &Project, instance: &Instance, links: Links) -> Check {
    optional_name("name", &instance.name)?;
    transform("placement", &instance.placement)?;
    if links == Links::Live {
        lookup::member_name(project, instance.member)?;
    }
    Ok(())
}

/// Closed loops are left to the assembly solver, which can name the joints in the loop.
pub(crate) fn joint(project: &Project, assembly: &Assembly, joint: &Joint, links: Links) -> Check {
    optional_name("name", &joint.name)?;
    frame(project, assembly, &joint.parent, links).within("parent")?;
    frame(project, assembly, &joint.child, links).within("child")?;
    motion(&joint.motion).within("motion")
}

fn frame(project: &Project, assembly: &Assembly, frame: &JointFrame, links: Links) -> Check {
    let instance = lookup::find(&assembly.instances, frame.instance)?;
    match &frame.at {
        FrameRef::Origin => Ok(()),
        FrameRef::Shape { shape } => model_shape(project, instance.member, "at.shape", shape, links),
    }
}

fn motion(motion: &JointMotion) -> Check {
    match motion {
        JointMotion::Rigid => Ok(()),
        JointMotion::Revolute { angle } => finite("angle", *angle),
        JointMotion::Slider { distance } => coordinate("distance", *distance),
        JointMotion::Cylindrical { angle, distance } => {
            finite("angle", *angle)?;
            coordinate("distance", *distance)
        }
        JointMotion::Planar { x, y, angle } => {
            coordinate("x", *x)?;
            coordinate("y", *y)?;
            finite("angle", *angle)
        }
    }
}

/// A face or edge of a finished part or of a board's plate, as joints and dimensions use them.
pub(crate) fn model_shape(project: &Project, of: Member, field: &str, shape: &ShapeRef, links: Links) -> Check {
    shape_ref(field, shape, &[ShapeKind::Face, ShapeKind::Edge])?;
    if links == Links::MayBeBroken {
        return Ok(());
    }
    match of {
        Member::Part(part) => {
            let part = lookup::find(&project.parts, part)?;
            shape.features().into_iter().try_for_each(|creator| lookup::find(&part.features, creator).map(drop))
        }
        Member::Board(board) => {
            lookup::find(&project.boards, board)?;
            // The whole plate is named after its board, as if that were the only step in it.
            let is_its_own = shape.features().iter().all(|creator| creator.0 == board.0);
            ensure(is_its_own, field, "must be a face or edge of the board")
        }
    }
}
