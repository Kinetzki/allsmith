//! The version of the project that readers see.

use std::sync::{Arc, PoisonError, RwLock};

use crate::{
    HistoryStep, Recovery, Snapshot,
    model::{Model, part_state},
};

#[derive(Debug)]
pub(crate) struct Published {
    pub snapshot: Arc<Snapshot>,
    pub model: Model,
    pub recovery: Recovery,
}

/// Where a version stands in the history of changes.
#[derive(Debug, Clone)]
pub(crate) struct Position {
    pub revision: u64,
    pub dirty: bool,
    pub unprotected: bool,
    pub undo: Option<HistoryStep>,
    pub redo: Option<HistoryStep>,
}

pub(crate) fn snapshot(model: &Model, position: Position) -> Snapshot {
    let Position { revision, dirty, unprotected, undo, redo } = position;
    Snapshot {
        revision,
        dirty,
        unprotected,
        project: Arc::clone(&model.project),
        parts: model.built.parts.iter().map(|(id, built)| (*id, part_state(built))).collect(),
        assemblies: model.built.assemblies.iter().map(|(id, state)| (*id, (**state).clone())).collect(),
        undo,
        redo,
    }
}

/// The lock is held only to swap or copy a pointer, so readers never wait for a change.
pub(crate) struct Notice(RwLock<Arc<Published>>);

impl Notice {
    pub fn new(published: Published) -> Self {
        Self(RwLock::new(Arc::new(published)))
    }

    pub fn read(&self) -> Arc<Published> {
        Arc::clone(&self.0.read().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn post(&self, published: Published) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(published);
    }
}
