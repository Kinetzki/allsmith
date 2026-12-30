//! Opening, changing, undoing and saving.

use std::{
    mem,
    ops::{Deref, DerefMut},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError, TryLockError,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

use allsmith_doc_model::{Command, files::from_files};
use allsmith_kernel_proto::Kernel;
use allsmith_part_library::Library;
use allsmith_project_store::ProjectRepository;

use crate::{
    Actor, ChangeOutcome, ChangeRequest, ErrorCode, HistoryStep, HostMode, Recovery, RecoveryAnswer, SessionError,
    SessionEvent, Snapshot, Transaction, Warning,
    admission::Admission,
    error_mapping::{while_reading, while_writing},
    history::Direction,
    labels::label,
    listeners::Listeners,
    model::{Built, Model},
    persistence::Persistence,
    problems::check_may_decide,
    published::Notice,
    settler::{Settler, open_boards},
    shape_files::NewCopies,
    shape_loader::Counted,
    workshop::Workshop,
    writer::{Writer, outcome},
};

#[derive(Clone)]
pub struct SessionDeps {
    pub kernel: Arc<dyn Kernel>,
    pub repository: Arc<dyn ProjectRepository>,
    pub library: Arc<dyn Library>,
}

/// Thread-safe. Changes queue one at a time; reads never wait for them.
pub struct Session {
    host: HostMode,
    pub(crate) workshop: Workshop,
    pub(crate) repository: Arc<dyn ProjectRepository>,
    pub(crate) library: Arc<dyn Library>,
    writer: Mutex<Writer>,
    /// Taken after `writer`, and only for a moment, so that closing never waits for a long change.
    admission: Mutex<Admission>,
    pub(crate) current: Notice,
    listeners: Arc<Listeners>,
    settler: Settler,
    pub(crate) cancelled: AtomicBool,
}

/// The change whose turn it is.
pub(crate) struct Turn<'a> {
    writer: MutexGuard<'a, Writer>,
    _goes_first: Counted<'a>,
}

impl Deref for Turn<'_> {
    type Target = Writer;

    fn deref(&self) -> &Writer {
        &self.writer
    }
}

impl DerefMut for Turn<'_> {
    fn deref_mut(&mut self) -> &mut Writer {
        &mut self.writer
    }
}

/// A step that is about to become the current version.
struct Step {
    actor: Actor,
    label: String,
    origin: Origin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origin {
    NewWork,
    /// New work of whoever has reserved what it changes.
    Reservation,
    History(Direction),
}

impl Session {
    /// Opens the repository's project, or starts an empty one named after the folder.
    ///
    /// Headless hosts get `RecoveryPending` when the app left unsaved work behind.
    pub fn open(deps: SessionDeps, host: HostMode) -> Result<Self, SessionError> {
        let SessionDeps { kernel, repository, library } = deps;
        let (persistence, project) = Persistence::open(Arc::clone(&repository))?;
        if persistence.recovery() != Recovery::None && host == HostMode::Headless {
            return Err(recovery_first("the app left unsaved work in this project; open the project there first"));
        }
        let listeners = Arc::<Listeners>::default();
        let workshop = Workshop::new(kernel, Arc::clone(&repository), library.clone(), Arc::clone(&listeners));
        let model = workshop.build(Arc::new(project), &Built::default())?;
        workshop.loader.want(&model);
        let writer = Writer::new(model, persistence);
        let settler = Settler::new(Arc::clone(&listeners));
        settler.post(writer.revision, open_boards(&writer.model.built.electronics));
        Ok(Self {
            host,
            workshop,
            repository,
            library,
            current: Notice::new(writer.published()),
            writer: Mutex::new(writer),
            admission: Mutex::default(),
            listeners,
            settler,
            cancelled: AtomicBool::new(false),
        })
    }

    pub fn snapshot(&self) -> Arc<Snapshot> {
        Arc::clone(&self.current.read().snapshot)
    }

    pub fn apply(&self, request: ChangeRequest) -> Result<ChangeOutcome, SessionError> {
        let ChangeRequest { actor, base_revision, commands, label } = request;
        logged(actor, "change", || {
            let mut writer = self.begin(actor, base_revision)?;
            self.change(&mut writer, actor, &commands, label)
        })
    }

    pub(crate) fn change(
        &self,
        writer: &mut Writer,
        actor: Actor,
        commands: &[Command],
        given_label: Option<String>,
    ) -> Result<ChangeOutcome, SessionError> {
        if commands.is_empty() {
            return Err(SessionError::new(ErrorCode::InvalidArgs, "there are no commands to apply"));
        }
        check_may_decide(actor, commands)?;
        let kind = label(commands);
        tracing::info!(kind, revision = writer.revision, "applying commands");
        let mut copies = NewCopies::new(&*self.repository);
        let commands = copies.make(&*self.library, commands);
        let next = self.workshop.change(&writer.model, &commands, &|| self.admission().check(actor))?;
        let outcome = self.commit_change(
            writer,
            next,
            Step { actor, label: given_label.unwrap_or(kind), origin: Origin::NewWork },
        )?;
        copies.keep();
        Ok(outcome)
    }

    /// For what can find that there is nothing to do.
    pub(crate) fn change_if_any(
        &self,
        writer: &mut Writer,
        actor: Actor,
        commands: &[Command],
        label: &str,
    ) -> Result<ChangeOutcome, SessionError> {
        if commands.is_empty() {
            return Ok(outcome(&writer.model, &writer.model, writer.revision, Vec::new()));
        }
        self.change(writer, actor, commands, Some(label.to_owned()))
    }

    /// For whoever has reserved what the command changes. Also returns the version that it leads to.
    pub(crate) fn change_reserved(
        &self,
        actor: Actor,
        command: Command,
        label: &str,
    ) -> Result<(ChangeOutcome, Model), SessionError> {
        let mut writer = self.lock();
        let next = self.workshop.change(&writer.model, &[command], &|| self.admission().check_open())?;
        let step = Step { actor, label: label.to_owned(), origin: Origin::Reservation };
        let outcome = self.commit_change(&mut writer, next, step)?;
        Ok((outcome, writer.model.clone()))
    }

    pub fn undo(&self, actor: Actor, base_revision: Option<u64>) -> Result<ChangeOutcome, SessionError> {
        logged(actor, "undo", || self.travel(Direction::Undo, actor, base_revision))
    }

    pub fn redo(&self, actor: Actor, base_revision: Option<u64>) -> Result<ChangeOutcome, SessionError> {
        logged(actor, "redo", || self.travel(Direction::Redo, actor, base_revision))
    }

    fn travel(
        &self,
        direction: Direction,
        actor: Actor,
        base_revision: Option<u64>,
    ) -> Result<ChangeOutcome, SessionError> {
        let mut writer = self.begin(actor, base_revision)?;
        let Some(change) = writer.history.next(direction).cloned() else {
            return Err(match direction {
                Direction::Undo => SessionError::new(ErrorCode::NothingToUndo, "there is nothing to undo"),
                Direction::Redo => SessionError::new(ErrorCode::NothingToRedo, "there is nothing to redo"),
            });
        };
        let next = match change.built {
            Some(built) => Model { project: change.project, built },
            None => self.workshop.build(change.project, &writer.model.built)?,
        };
        let label = format!("{direction:?}: {}", change.step.label);
        self.commit(&mut writer, next, Step { actor, label, origin: Origin::History(direction) })
    }

    /// Runs `body` against a private copy and commits it as one undo step.
    /// An error from `body`, or a cancel, leaves the project untouched.
    pub fn transaction<R>(
        &self,
        actor: Actor,
        base_revision: Option<u64>,
        label: &str,
        body: impl FnOnce(&mut Transaction<'_>) -> Result<R, SessionError>,
    ) -> Result<(R, ChangeOutcome), SessionError> {
        logged(actor, "transaction", || {
            let mut writer = self.begin(actor, base_revision)?;
            {
                // Closing and locking agents out also cancel, which must not be forgotten here.
                let admission = self.admission();
                admission.check(actor)?;
                self.cancelled.store(false, Ordering::SeqCst);
            }
            let _running = self.listeners.start_transaction(actor, label);
            let mut transaction = Transaction::new(self, actor, self.current.read());
            let value = body(&mut transaction)?;
            transaction.check_not_cancelled()?;
            let (changed, copies) = transaction.into_changes();
            let outcome = match changed {
                Some(next) => self.commit_change(
                    &mut writer,
                    next,
                    Step { actor, label: label.to_owned(), origin: Origin::NewWork },
                )?,
                None => outcome(&writer.model, &writer.model, writer.revision, Vec::new()),
            };
            copies.keep();
            Ok((value, outcome))
        })
    }

    /// Makes the running transaction, if any, fail with `Cancelled`.
    pub fn cancel_transaction(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    /// Lets agents change the project, as they may from the start, or locks them out. A change
    /// of theirs that is still running is then refused.
    pub fn admit_agents(&self, admitted: bool) {
        let mut admission = self.admission();
        admission.keeps_agents_out = !admitted;
        if !admitted {
            self.cancel_transaction();
        }
    }

    /// Refuses everything that would change the project from now on, including a change that is
    /// still running. `discard` also clears the unsaved work of this run out of the journal.
    /// The session stays open when that fails.
    pub fn close(&self, discard: bool) -> Result<(), SessionError> {
        let mut admission = self.admission();
        let current = self.current.read();
        // A damaged journal holds nothing from this run.
        if discard && current.snapshot.dirty && current.recovery != Recovery::Damaged {
            self.repository.clear_journal().map_err(while_writing)?;
        }
        admission.is_closed = true;
        self.cancel_transaction();
        Ok(())
    }

    /// Whether the project on disk could be opened, for a user who is about to give up unsaved
    /// work for it.
    pub fn check_files(&self) -> Result<(), SessionError> {
        if let Some(files) = self.repository.peek().map_err(while_reading)? {
            from_files(&files)?;
        }
        Ok(())
    }

    /// Counts a change and a routing job that are still running, because they may be about to make some (A173).
    pub fn has_unsaved_work(&self) -> bool {
        self.snapshot().dirty
            || self.admission().reserved.is_some()
            || matches!(self.writer.try_lock(), Err(TryLockError::WouldBlock))
    }

    pub fn save(&self) -> Result<(), SessionError> {
        self.save_as(Actor::User, None)
    }

    /// Takes the revision that the agent has read, so that it never saves what it does not know (A276).
    pub fn save_for_agent(&self, base_revision: Option<u64>) -> Result<(), SessionError> {
        self.save_as(Actor::Agent, base_revision)
    }

    fn save_as(&self, actor: Actor, base_revision: Option<u64>) -> Result<(), SessionError> {
        logged(actor, "save", || {
            let mut writer = self.lock();
            let admission = self.admission();
            admission.check(actor)?;
            writer.check_base(actor, base_revision)?;
            let project = Arc::clone(&writer.model.project);
            writer.persistence.save(&project)?;
            writer.dirty = false;
            self.current.post(writer.published());
            self.listeners.emit(&SessionEvent::Saved { revision: writer.revision });
            Ok(())
        })
    }

    /// What `recover` can restore or clear away.
    pub fn recovery(&self) -> Recovery {
        self.current.read().recovery
    }

    /// Restores the unsaved work as one undoable step, or discards it for good. The warnings
    /// are about the work that is open afterwards.
    pub fn recover(&self, answer: RecoveryAnswer) -> Result<Vec<Warning>, SessionError> {
        logged(Actor::User, "recover", || {
            let mut writer = self.lock();
            if writer.persistence.recovery() == Recovery::None {
                return Ok(Vec::new());
            }
            if answer != RecoveryAnswer::Discard {
                let over_changes = answer == RecoveryAnswer::RestoreOverChanges;
                return Ok(self.restore(&mut writer, Actor::User, over_changes)?.warnings);
            }
            let admission = self.admission();
            admission.check(Actor::User)?;
            writer.persistence.discard_journal()?;
            let project = Arc::clone(&writer.model.project);
            let warning = if writer.dirty { writer.persistence.journal(&project) } else { None };
            self.current.post(writer.published());
            Ok(warning.into_iter().collect())
        })
    }

    /// The only answer that is an agent's to give. What it would lose, only the user gives up (A278).
    pub fn restore_for_agent(&self, base_revision: Option<u64>) -> Result<ChangeOutcome, SessionError> {
        logged(Actor::Agent, "recover", || {
            let mut writer = self.lock();
            self.admission().check(Actor::Agent)?;
            writer.check_base(Actor::Agent, base_revision)?;
            if writer.persistence.recovery() == Recovery::None {
                return Err(SessionError::new(ErrorCode::NotFound, "no earlier run has left unsaved work behind"));
            }
            self.restore(&mut writer, Actor::Agent, false)
        })
    }

    fn restore(&self, writer: &mut Writer, actor: Actor, over_changes: bool) -> Result<ChangeOutcome, SessionError> {
        let recovered = writer.persistence.read_recovered(over_changes)?;
        let next = self.workshop.build(Arc::new(recovered.project), &writer.model.built)?;
        writer.persistence.accept(recovered.files);
        let label = "Recover unsaved work".to_owned();
        self.commit(writer, next, Step { actor, label, origin: Origin::NewWork })
    }

    /// How long questions wait for 3D shapes, and pictures also for copper areas.
    #[cfg(feature = "testing")]
    pub fn wait_for_shapes_at_most(&self, longest: std::time::Duration) {
        self.workshop.loader.wait_at_most(longest);
    }

    /// The listener runs on the changing thread and must return quickly. It may read the
    /// session but not change it.
    pub fn subscribe(&self, listener: Box<dyn Fn(&SessionEvent) + Send + Sync>) {
        self.listeners.add(listener);
    }

    /// Waits for earlier changes to finish, then checks that this one may go ahead.
    pub(crate) fn begin(&self, actor: Actor, base_revision: Option<u64>) -> Result<Turn<'_>, SessionError> {
        let writer = self.lock();
        self.admission().check(actor)?;
        if writer.persistence.recovery() == Recovery::Available {
            return Err(recovery_first("the user has to restore or discard recovered work first"));
        }
        writer.check_base(actor, base_revision)?;
        Ok(writer)
    }

    /// Only a transaction body or a listener can panic in here, and neither runs while the
    /// writer is half changed.
    fn lock(&self) -> Turn<'_> {
        let goes_first = self.workshop.loader.change();
        Turn { writer: self.writer.lock().unwrap_or_else(PoisonError::into_inner), _goes_first: goes_first }
    }

    pub(crate) fn admission(&self) -> MutexGuard<'_, Admission> {
        self.admission.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// An undo step that takes nothing back would look like a broken undo.
    fn commit_change(&self, writer: &mut Writer, next: Model, step: Step) -> Result<ChangeOutcome, SessionError> {
        if next.is_same_as(&writer.model) {
            return Ok(outcome(&writer.model, &writer.model, writer.revision, Vec::new()));
        }
        self.commit(writer, next, step)
    }

    /// Makes `next` durable, then current. Nothing has changed when this fails.
    fn commit(&self, writer: &mut Writer, next: Model, step: Step) -> Result<ChangeOutcome, SessionError> {
        let Step { actor, label, origin } = step;
        let admission = self.admission();
        if origin == Origin::Reservation {
            admission.check_open()?;
        } else {
            admission.check(actor)?;
            admission.reserved.map_or(Ok(()), |reserved| reserved.check(&writer.model, &next))?;
        }
        let warnings = match self.host {
            HostMode::Headless => {
                writer.persistence.save(&next.project)?;
                Vec::new()
            }
            HostMode::App => writer.persistence.journal(&next.project).into_iter().collect(),
        };
        let before = mem::replace(&mut writer.model, next);
        before.built.electronics.make_way(&writer.model.built.electronics);
        writer.revision += 1;
        writer.dirty = self.host == HostMode::App;
        let outcome = outcome(&before, &writer.model, writer.revision, warnings);
        match origin {
            Origin::History(direction) => writer.history.travel(direction, before),
            Origin::NewWork | Origin::Reservation => {
                writer.history.record(HistoryStep { label: label.clone(), actor }, before);
            }
        }
        // Before anyone else can settle them, so that none is left out.
        let open = open_boards(&writer.model.built.electronics);
        // Before anyone can ask about this version, or they would find nothing to wait for.
        self.workshop.loader.want(&writer.model);
        self.current.post(writer.published());
        let (revision, changed) = (outcome.revision, outcome.changed.clone());
        self.listeners.emit(&SessionEvent::Changed { revision, actor, label, changed });
        self.settler.post(revision, open);
        Ok(outcome)
    }
}

fn recovery_first(message: &str) -> SessionError {
    SessionError::new(ErrorCode::RecoveryPending, message)
}

pub(crate) fn logged<R>(
    actor: Actor,
    operation: &str,
    run: impl FnOnce() -> Result<R, SessionError>,
) -> Result<R, SessionError> {
    let started = Instant::now();
    let result = run();
    let error = result.as_ref().err().map(|error| error.code);
    tracing::info!(?actor, operation, elapsed = ?started.elapsed(), ?error, "session");
    result
}
