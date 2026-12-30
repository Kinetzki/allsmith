//! Finding things by id, and what errors call them.

use allsmith_doc_checks::identified;
pub(crate) use allsmith_doc_checks::{Identified, find, find_mut, not_found, position, remove};

use crate::*;

/// The name of the part or board that an instance shows.
pub(crate) fn member_name(project: &Project, member: Member) -> Result<&str, DocError> {
    Ok(match member {
        Member::Part(part) => &find(&project.parts, part)?.name,
        Member::Board(board) => &find(&project.boards, board)?.name,
    })
}

identified! {
    Part, PartId, "part";
    Feature, FeatureId, "feature";
    SketchEntity, EntityId, "sketch entity";
    SketchConstraint, ConstraintId, "constraint";
    Assembly, AssemblyId, "assembly";
    Instance, InstanceId, "instance";
    Joint, JointId, "joint";
    Drawing, DrawingId, "drawing";
    DrawingView, ViewId, "view";
    Dimension, DimensionId, "dimension";
    Note, NoteId, "note";
}
