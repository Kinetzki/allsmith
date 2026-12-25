//! Works out copper areas in the background, always for the newest version of each board (A134).

use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    thread::{self, JoinHandle},
};

use allsmith_doc_model::BoardId;
use allsmith_electronics_builder::{BoardVersion, ElectronicsState};

use crate::{SessionEvent, listeners::Listeners};

pub(crate) struct Settler {
    inbox: Arc<Inbox>,
    thread: Option<JoinHandle<()>>,
}

#[derive(Default)]
struct Inbox {
    task: Mutex<Task>,
    changed: Condvar,
}

/// What the current version of the project still lacks. Boards of earlier versions are not in here any more.
#[derive(Default)]
struct Task {
    revision: u64,
    boards: OpenBoards,
    is_closed: bool,
}

/// Boards whose areas are still those of an earlier version.
pub(crate) type OpenBoards = Vec<(BoardId, Arc<BoardVersion>)>;

pub(crate) fn open_boards(electronics: &ElectronicsState) -> OpenBoards {
    let open = electronics.boards.iter().filter(|(_, version)| !version.state().is_settled);
    open.map(|(id, version)| (*id, Arc::clone(version))).collect()
}

impl Settler {
    pub fn new(listeners: Arc<Listeners>) -> Self {
        let inbox = Arc::<Inbox>::default();
        let own = Arc::clone(&inbox);
        Self { inbox, thread: Some(thread::spawn(move || own.work(&listeners))) }
    }

    /// Drops whatever is left of earlier versions.
    pub fn post(&self, revision: u64, boards: OpenBoards) {
        *self.inbox.task() = Task { revision, boards, is_closed: false };
        self.inbox.changed.notify_all();
    }
}

impl Drop for Settler {
    fn drop(&mut self) {
        *self.inbox.task() = Task { is_closed: true, ..Task::default() };
        self.inbox.changed.notify_all();
        // A listener can be the last one to hold the session. The thread cannot wait for itself then.
        let other = self.thread.take().filter(|thread| thread.thread().id() != thread::current().id());
        if other.is_some_and(|thread| thread.join().is_err()) {
            tracing::error!("the background work on boards ended with a panic");
        }
    }
}

impl Inbox {
    fn task(&self) -> MutexGuard<'_, Task> {
        self.task.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn work(&self, listeners: &Listeners) {
        while let Some((id, version)) = self.next() {
            let is_wanted = || self.task().boards.iter().any(|(_, open)| Arc::ptr_eq(open, &version));
            let result = catch_unwind(AssertUnwindSafe(|| version.settle(&is_wanted).is_some()));
            if matches!(result, Ok(false)) {
                continue;
            }
            // Also after a panic. Otherwise the same board would come up again and again.
            let revision = self.finish(&version);
            if result.is_err() {
                tracing::error!(board = %id, "the areas of a board cannot be worked out");
            } else if let Some(revision) = revision {
                listeners.emit(&SessionEvent::Settled { revision, board: id });
            }
        }
    }

    /// Waits until there is something to do. `None` when the session ends.
    fn next(&self) -> Option<(BoardId, Arc<BoardVersion>)> {
        let is_idle = |task: &mut Task| task.boards.is_empty() && !task.is_closed;
        let task = self.changed.wait_while(self.task(), is_idle).unwrap_or_else(PoisonError::into_inner);
        task.boards.first().cloned()
    }

    /// The revision that the board belongs to, or `None` when there is a newer version of it.
    fn finish(&self, version: &Arc<BoardVersion>) -> Option<u64> {
        let mut task = self.task();
        let place = task.boards.iter().position(|(_, open)| Arc::ptr_eq(open, version))?;
        task.boards.remove(place);
        Some(task.revision)
    }
}
