//! Everything that only reads the project. What changes it belongs to `Session` and `Transaction`.

mod cables;
mod electronics;
mod interference;
mod lifting;
mod measuring;
mod nets;
mod problems;
mod scene;
mod shapes;
mod sheets;
mod similar;
mod tracks;
mod weights;

use std::{sync::Arc, time::Instant};

use allsmith_doc_model::{AssemblyId, BoardId};
use allsmith_project_store::ProjectRepository;
pub use cables::{Cable, KnownPlug, PlugName};
pub use interference::LARGEST_GAP;
pub use lifting::{Lifted, LooseLine};
pub use measuring::{MeasuredPair, MeasuredThing};
pub use similar::{MissingShape, ShapeInSight};
pub use tracks::{TrackEnd, TrackPreview};
pub use weights::Weight;

use crate::{
    Actor, Session, SessionError, Snapshot, Transaction,
    live_kernel::LiveKernel,
    model::Model,
    published::Published,
    shape_loader::{Counted, ShapeLoader},
};

/// One version of the project. It goes on answering from that version while the project changes. Only copper areas and
/// 3D shapes that are still being worked out appear in the answers as soon as they are there.
pub struct ProjectView<'a> {
    session: &'a Session,
    version: Version<'a>,
}

enum Version<'a> {
    /// The one that everybody saw when the view was taken.
    Published(Arc<Published>),
    /// What a running transaction has changed so far.
    Uncommitted(&'a Transaction<'a>),
}

impl Session {
    /// The project as it is now, for everything that only asks.
    pub fn view(&self) -> ProjectView<'_> {
        ProjectView { session: self, version: Version::Published(self.current.read()) }
    }
}

impl Transaction<'_> {
    /// With what the transaction has changed so far.
    pub fn view(&self) -> ProjectView<'_> {
        ProjectView { session: self.session, version: Version::Uncommitted(self) }
    }
}

impl ProjectView<'_> {
    pub fn snapshot(&self) -> Arc<Snapshot> {
        match &self.version {
            Version::Published(published) => Arc::clone(&published.snapshot),
            Version::Uncommitted(transaction) => transaction.snapshot(),
        }
    }

    pub fn revision(&self) -> u64 {
        match &self.version {
            Version::Published(published) => published.snapshot.revision,
            Version::Uncommitted(transaction) => transaction.base_revision(),
        }
    }

    /// Whether this is the view of a running transaction, which nobody else can see.
    pub fn is_uncommitted(&self) -> bool {
        matches!(self.version, Version::Uncommitted(_))
    }

    pub(crate) fn model(&self) -> &Model {
        match &self.version {
            Version::Published(published) => &published.model,
            Version::Uncommitted(transaction) => transaction.model(),
        }
    }

    /// Before and during whatever takes long, because a transaction can be cancelled or run out of time.
    /// For the files that the project only names.
    pub(crate) fn repository(&self) -> &dyn ProjectRepository {
        &*self.session.repository
    }

    fn check_may_go_on(&self) -> Result<(), SessionError> {
        match &self.version {
            Version::Published(_) => Ok(()),
            Version::Uncommitted(transaction) => transaction.check_may_go_on(),
        }
    }

    /// Waits until the copper areas of the board belong to this version.
    fn settle(&self, board: BoardId) -> Result<(), SessionError> {
        self.settle_while(board, &|| true)
    }

    /// Goes on with the areas from before as soon as nobody wants to wait any longer.
    fn settle_while(&self, board: BoardId, is_wanted: &(dyn Fn() -> bool + Sync)) -> Result<(), SessionError> {
        self.model().settle(board, &|| is_wanted() && self.check_may_go_on().is_ok())?;
        self.check_may_go_on()
    }

    /// Until when a question waits that is asked now.
    fn deadline(&self) -> Instant {
        self.session.workshop.loader.deadline()
    }

    /// With the 3D shapes that are loaded by now.
    fn shown_model(&self) -> Model {
        self.session.workshop.with_loaded_shapes(self.model())
    }

    /// Answers with the 3D shapes in these assemblies, after waiting for them, but for 45 seconds at most (A180).
    pub(crate) fn with_shapes<R>(
        &self,
        assemblies: &[AssemblyId],
        answer: impl FnOnce(&Model) -> Result<R, SessionError>,
    ) -> Result<R, SessionError> {
        let is_waiting = || {
            let model = self.shown_model();
            assemblies.iter().any(|assembly| model.is_waiting_for_shapes(*assembly))
        };
        self.after_shapes(self.deadline(), &is_waiting, || answer(&self.shown_model()))
    }

    /// Answers as soon as nothing waits for 3D shapes any longer, but no later than then.
    fn after_shapes<R>(
        &self,
        until: Instant,
        is_waiting: &dyn Fn() -> bool,
        answer: impl FnOnce() -> Result<R, SessionError>,
    ) -> Result<R, SessionError> {
        self.check_may_go_on()?;
        let _question = self.own_question();
        let may_go_on = || match &self.version {
            Version::Published(_) => self.session.admission().check(Actor::User),
            Version::Uncommitted(transaction) => transaction.check_may_go_on(),
        };
        self.session.workshop.loader.wait(until, &|| !is_waiting(), &may_go_on)?;
        answer()
    }

    /// The geometry worker, which builds again whatever it has lost of the model.
    pub(crate) fn kernel<'m>(&'m self, model: &'m Model) -> LiveKernel<'m> {
        LiveKernel { workshop: &self.session.workshop, model }
    }

    fn own_question(&self) -> Option<OwnQuestion<'_>> {
        let Version::Uncommitted(transaction) = &self.version else { return None };
        let loader = &self.session.workshop.loader;
        let counted = loader.own_question();
        loader.want(transaction.model());
        Some(OwnQuestion { loader, base: transaction.base_model(), _counted: counted })
    }
}

/// While a transaction asks for something, the shapes that its own version needs are loaded, and then again those of
/// the version that everybody sees.
struct OwnQuestion<'a> {
    loader: &'a ShapeLoader,
    base: &'a Model,
    _counted: Counted<'a>,
}

impl Drop for OwnQuestion<'_> {
    fn drop(&mut self) {
        self.loader.want(self.base);
    }
}
