//! The undo and redo stacks.

use std::sync::Arc;

use allsmith_doc_model::Project;

use crate::{
    HistoryStep,
    model::{Built, Model},
};

/// Older versions keep only their document. Undoing that far builds the geometry again.
const STEPS_WITH_GEOMETRY: usize = 50;

/// A change, with the version of the project to return to.
#[derive(Debug, Clone)]
pub(crate) struct Change {
    pub step: HistoryStep,
    pub project: Arc<Project>,
    pub built: Option<Built>,
}

#[derive(Debug, Default)]
pub(crate) struct History {
    undo: Vec<Change>,
    redo: Vec<Change>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Direction {
    Undo,
    Redo,
}

impl History {
    pub fn next(&self, direction: Direction) -> Option<&Change> {
        match direction {
            Direction::Undo => self.undo.last(),
            Direction::Redo => self.redo.last(),
        }
    }

    pub fn record(&mut self, step: HistoryStep, before: Model) {
        self.redo.clear();
        push(&mut self.undo, step, before);
    }

    /// Moves the latest step to the other stack, where it leads back to `current`.
    pub fn travel(&mut self, direction: Direction, current: Model) {
        let (from, to) = match direction {
            Direction::Undo => (&mut self.undo, &mut self.redo),
            Direction::Redo => (&mut self.redo, &mut self.undo),
        };
        if let Some(Change { step, .. }) = from.pop() {
            push(to, step, current);
        }
    }
}

fn push(steps: &mut Vec<Change>, step: HistoryStep, model: Model) {
    steps.push(Change { step, project: model.project, built: Some(model.built) });
    if let Some(old) = steps.len().checked_sub(STEPS_WITH_GEOMETRY + 1) {
        steps[old].built = None;
    }
}
