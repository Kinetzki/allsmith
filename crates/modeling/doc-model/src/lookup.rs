//! Finding things by id, with `NotFound` when they are missing.

use std::fmt::Display;

use crate::*;

pub(crate) trait Identified {
    type Id: Copy + Ord + Display;
    const WHAT: &'static str;
    fn id(&self) -> Self::Id;
}

macro_rules! identified {
    ($($item:ty, $id:ty, $what:literal;)+) => {$(
        impl Identified for $item {
            type Id = $id;
            const WHAT: &'static str = $what;
            fn id(&self) -> $id {
                self.id
            }
        }
    )+};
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
}

pub(crate) fn not_found<T: Identified>(id: T::Id) -> DocError {
    DocError::NotFound { what: T::WHAT, id: id.to_string() }
}

pub(crate) fn position<T: Identified>(items: &[T], id: T::Id) -> Result<usize, DocError> {
    items.iter().position(|item| item.id() == id).ok_or_else(|| not_found::<T>(id))
}

pub(crate) fn find<T: Identified>(items: &[T], id: T::Id) -> Result<&T, DocError> {
    items.iter().find(|item| item.id() == id).ok_or_else(|| not_found::<T>(id))
}

pub(crate) fn find_mut<T: Identified>(items: &mut [T], id: T::Id) -> Result<&mut T, DocError> {
    items.iter_mut().find(|item| item.id() == id).ok_or_else(|| not_found::<T>(id))
}

pub(crate) fn remove<T: Identified>(items: &mut Vec<T>, id: T::Id) -> Result<T, DocError> {
    let index = position(items, id)?;
    Ok(items.remove(index))
}
