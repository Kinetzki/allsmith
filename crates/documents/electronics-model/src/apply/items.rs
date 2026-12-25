//! Lists of things that edits name by their ids.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use allsmith_doc_checks::{Check, Identified, not_found};

/// Where the items of a list are, so that a change with many edits does not look through it for each of them.
pub struct Index<T: Identified>(Option<BTreeMap<T::Id, usize>>);

impl<T: Identified> Default for Index<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<T: Identified + Clone> Index<T> {
    /// New items come last, the others take the place of the one with their id.
    pub fn put(&mut self, list: &mut Vec<Arc<T>>, items: &[T]) {
        if items.is_empty() {
            return;
        }
        let places =
            self.0.get_or_insert_with(|| list.iter().zip(0..).map(|(item, place)| (item.id(), place)).collect());
        for item in items {
            let place = *places.entry(item.id()).or_insert(list.len());
            match list.get_mut(place) {
                Some(old) => *old = Arc::new(item.clone()),
                None => list.push(Arc::new(item.clone())),
            }
        }
    }

    pub fn take(&mut self, list: &mut Vec<Arc<T>>, ids: &[T::Id]) -> Check {
        if ids.is_empty() {
            return Ok(());
        }
        self.0 = None;
        let mut wanted: BTreeSet<T::Id> = ids.iter().copied().collect();
        list.retain(|item| !wanted.remove(&item.id()));
        none_left::<T>(&wanted)
    }
}

/// Fails if some of the ids that were looked for did not turn up.
pub fn none_left<T: Identified>(wanted: &BTreeSet<T::Id>) -> Check {
    wanted.first().map_or(Ok(()), |missing| Err(not_found::<T>(*missing)))
}
