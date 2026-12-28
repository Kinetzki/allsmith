//! Loads the 3D shapes of boards in the background, one after the other. Whatever changes the project goes first
//! (A179).

use std::{
    collections::BTreeSet,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use allsmith_board_solid::{Loading, Shapes};
use allsmith_doc_model::BoardId;

use crate::{
    SessionError, SessionEvent,
    listeners::Listeners,
    model::{Built, Model},
    workshop::MayGoOn,
};

/// How long a question waits for shapes that are still loading (A180), together with copper areas for a picture (A528).
const LONGEST_WAIT: Duration = Duration::from_secs(45);
/// How often a question that waits makes sure that somebody still wants the answer.
const LOOK: Duration = Duration::from_millis(100);
/// How long the next portion of a question lets changes go first. After that it gets its turn in between, because a
/// script can go on for much longer.
const PATIENCE: Duration = Duration::from_secs(5);

pub(crate) struct ShapeLoader {
    desk: Arc<Desk>,
    thread: Option<JoinHandle<()>>,
}

struct Desk {
    shapes: Shapes,
    state: Mutex<State>,
    changed: Condvar,
}

struct State {
    /// Of the version whose shapes are wanted.
    built: Built,
    /// Boards that somebody has looked at by themselves. Some of them may be gone since.
    looked_at: BTreeSet<BoardId>,
    /// Changes of the project that run or wait for their turn.
    changes: usize,
    /// Questions of a running change itself, which cannot wait until it is over.
    own_questions: usize,
    /// Counts how often somebody said what is wanted.
    orders: u64,
    /// The last order of which nothing is left to do.
    done: u64,
    longest_wait: Duration,
    is_closed: bool,
}

impl State {
    fn is_idle(&self) -> bool {
        self.done == self.orders
    }

    fn lets_changes_go_first(&self) -> bool {
        self.changes > 0 && self.own_questions == 0
    }
}

/// Counts as long as it exists.
pub(crate) struct Counted<'a> {
    desk: &'a Desk,
    counter: fn(&mut State) -> &mut usize,
}

impl Drop for Counted<'_> {
    fn drop(&mut self) {
        *(self.counter)(&mut self.desk.state()) -= 1;
        self.desk.changed.notify_all();
    }
}

impl ShapeLoader {
    pub fn new(shapes: Shapes, listeners: Arc<Listeners>) -> Self {
        let state = State {
            built: Built::default(),
            looked_at: BTreeSet::new(),
            changes: 0,
            own_questions: 0,
            orders: 0,
            done: 0,
            longest_wait: LONGEST_WAIT,
            is_closed: false,
        };
        let desk = Arc::new(Desk { shapes, state: Mutex::new(state), changed: Condvar::new() });
        let own = Arc::clone(&desk);
        Self { desk, thread: Some(thread::spawn(move || own.work(&listeners))) }
    }

    pub fn shapes(&self) -> &Shapes {
        &self.desk.shapes
    }

    /// From now on, only shapes of this version are loaded: those of the boards that stand in its assemblies, and of
    /// those that somebody has looked at.
    pub fn want(&self, model: &Model) {
        let mut state = self.desk.state();
        state.built = model.built.clone();
        self.desk.order(&mut state);
    }

    /// From now on, the shapes of this board are loaded as well, also when it stands in no assembly (A517).
    pub fn look_at(&self, board: BoardId) {
        let mut state = self.desk.state();
        if state.looked_at.insert(board) {
            self.desk.order(&mut state);
        }
    }

    /// Has to be held from before a change waits for its turn until it is over.
    pub fn change(&self) -> Counted<'_> {
        self.count(|state| &mut state.changes)
    }

    /// Has to be held while a change asks something that needs shapes. Otherwise it would wait for its own end.
    pub fn own_question(&self) -> Counted<'_> {
        self.count(|state| &mut state.own_questions)
    }

    /// Until when a question waits that is asked now.
    pub fn deadline(&self) -> Instant {
        Instant::now() + self.desk.state().longest_wait
    }

    /// Waits until `is_enough`, but no longer than there is something left to load, and at most until then.
    pub fn wait(
        &self,
        until: Instant,
        is_enough: &dyn Fn() -> bool,
        may_go_on: MayGoOn<'_>,
    ) -> Result<(), SessionError> {
        loop {
            // Looked up first. Otherwise the last shape could come in between, unseen.
            let is_idle = self.desk.state().is_idle();
            let left = until.saturating_duration_since(Instant::now());
            if is_enough() || is_idle || left.is_zero() {
                return Ok(());
            }
            may_go_on()?;
            drop(self.desk.changed.wait_timeout(self.desk.state(), left.min(LOOK)));
        }
    }

    /// Before each portion of a long question. The geometry worker would otherwise serve them all in a row.
    pub fn let_changes_go_first(&self) {
        let is_busy = |state: &mut State| state.lets_changes_go_first() && !state.is_closed;
        drop(self.desk.changed.wait_timeout_while(self.desk.state(), PATIENCE, is_busy));
    }

    #[cfg(feature = "testing")]
    pub fn wait_at_most(&self, longest: Duration) {
        self.desk.state().longest_wait = longest;
    }

    fn count(&self, counter: fn(&mut State) -> &mut usize) -> Counted<'_> {
        *counter(&mut self.desk.state()) += 1;
        self.desk.changed.notify_all();
        Counted { desk: &self.desk, counter }
    }
}

impl Drop for ShapeLoader {
    fn drop(&mut self) {
        self.desk.state().is_closed = true;
        self.desk.changed.notify_all();
        // A listener can be the last one to hold the session. The thread cannot wait for itself then.
        let other = self.thread.take().filter(|thread| thread.thread().id() != thread::current().id());
        if other.is_some_and(|thread| thread.join().is_err()) {
            tracing::error!("loading 3D shapes ended with a panic");
        }
    }
}

impl Desk {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// First come the boards that somebody has looked at. The state stays locked, so that nobody who has seen less gets
    /// the last word.
    fn order(&self, state: &mut State) {
        let State { built, looked_at, orders, .. } = state;
        let in_assemblies = built.solids.keys().filter(|id| !looked_at.contains(id));
        self.shapes.want(looked_at.iter().chain(in_assemblies).filter_map(|id| {
            let version = built.electronics.boards.get(id)?;
            Some((*id, version.state().footprints.as_slice()))
        }));
        *orders += 1;
        self.changed.notify_all();
    }

    fn work(&self, listeners: &Listeners) {
        while let Some(order) = self.next() {
            let boards = match catch_unwind(AssertUnwindSafe(|| self.shapes.load_next())) {
                Ok(Loading::Changed { boards }) => boards,
                Ok(Loading::Done) => {
                    self.finish(order);
                    continue;
                }
                Ok(Loading::Postponed { reason }) => {
                    tracing::warn!(reason, "3D shapes are not loaded before the next change");
                    self.finish(order);
                    continue;
                }
                Err(_) => {
                    tracing::error!("a 3D shape cannot be loaded");
                    self.finish(order);
                    continue;
                }
            };
            self.changed.notify_all();
            if !boards.is_empty() {
                listeners.emit(&SessionEvent::ShapesLoaded { boards });
            }
        }
    }

    /// Waits until there is something to load and nothing goes first. `None` when the session ends.
    fn next(&self) -> Option<u64> {
        let has_to_wait = |state: &mut State| !state.is_closed && (state.is_idle() || state.lets_changes_go_first());
        let state = self.changed.wait_while(self.state(), has_to_wait).unwrap_or_else(PoisonError::into_inner);
        (!state.is_closed).then_some(state.orders)
    }

    /// Orders that came in the meantime are still open.
    fn finish(&self, order: u64) {
        self.state().done = order;
        self.changed.notify_all();
    }
}
