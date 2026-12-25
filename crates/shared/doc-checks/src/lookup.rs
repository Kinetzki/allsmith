//! Finding things by id, with `NotFound` when they are missing.

use std::{fmt::Display, sync::Arc};

use crate::DocError;

pub trait Identified {
    type Id: Copy + Ord + Display;
    const WHAT: &'static str;
    fn id(&self) -> Self::Id;
}

impl<T: Identified> Identified for Arc<T> {
    type Id = T::Id;
    const WHAT: &'static str = T::WHAT;
    fn id(&self) -> T::Id {
        self.as_ref().id()
    }
}

/// Implements `Identified` for types with a field `id`.
#[macro_export]
macro_rules! identified {
    ($($item:ty, $id:ty, $what:literal;)+) => {$(
        impl $crate::Identified for $item {
            type Id = $id;
            const WHAT: &'static str = $what;
            fn id(&self) -> $id {
                self.id
            }
        }
    )+};
}

pub fn not_found<T: Identified>(id: T::Id) -> DocError {
    DocError::NotFound { what: T::WHAT, id: id.to_string() }
}

pub fn position<T: Identified>(items: &[T], id: T::Id) -> Result<usize, DocError> {
    items.iter().position(|item| item.id() == id).ok_or_else(|| not_found::<T>(id))
}

pub fn find<T: Identified>(items: &[T], id: T::Id) -> Result<&T, DocError> {
    items.iter().find(|item| item.id() == id).ok_or_else(|| not_found::<T>(id))
}

pub fn find_mut<T: Identified>(items: &mut [T], id: T::Id) -> Result<&mut T, DocError> {
    items.iter_mut().find(|item| item.id() == id).ok_or_else(|| not_found::<T>(id))
}

pub fn remove<T: Identified>(items: &mut Vec<T>, id: T::Id) -> Result<T, DocError> {
    let index = position(items, id)?;
    Ok(items.remove(index))
}
