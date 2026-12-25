use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use allsmith_doc_model::Command;
use allsmith_electronics_model::{Board, testing::Sample};
use allsmith_ids::BoardId;
use allsmith_part_library::testing::MemoryLibrary;
use allsmith_router_client::{
    Round, RouterError, Stop,
    testing::{Call, FakeRouter},
};
use allsmith_session::{
    Actor, ChangeOutcome, ChangeRequest, HostMode, Session, SessionDeps, SessionError,
    testing::{FakeKernel, MemoryRepository, samples::electronics},
};

pub use crate::testing::until_stopped;
use crate::{RouteRequest, RoutingJobs, RoutingReport, testing};

/// Long enough for everything that a test waits for.
pub const SOON: Duration = Duration::from_secs(20);

/// R1 to R3 in a row, 10 mm apart in the middle of a board of 50 by 30 mm, with `A` on their first pins and `B` on
/// their second. For the router, these nets are N1 and N2, and it counts from the middle of the board.
pub struct Bench {
    pub session: Arc<Session>,
    pub board: BoardId,
    pub jobs: RoutingJobs,
    pub router: Arc<FakeRouter>,
    heard: Arc<Mutex<Vec<RoutingReport>>>,
}

type Answer = Result<Round, RouterError>;

impl Bench {
    pub fn new(router: impl Fn(&Call, &Stop) -> Answer + Send + Sync + 'static) -> Self {
        let names = ["R1", "R2", "R3"];
        let sample = Sample::new().with("R", &names);
        let sample = sample.connect("A", &names.map(|name| (name, "1"))).connect("B", &names.map(|name| (name, "2")));
        Self::with(sample, |_| {}, router)
    }

    pub fn with(
        sample: Sample,
        adapt: impl FnOnce(&mut Board),
        router: impl Fn(&Call, &Stop) -> Answer + Send + Sync + 'static,
    ) -> Self {
        let mut board = sample.board();
        adapt(&mut board);
        let id = board.id;
        let symbols = sample.symbols.iter().map(|symbol| (**symbol).clone());
        let library = MemoryLibrary::new(symbols, sample.footprints.iter().map(|footprint| (**footprint).clone()));
        let deps = SessionDeps {
            kernel: Arc::new(FakeKernel::new()),
            repository: Arc::new(MemoryRepository::new()),
            library: Arc::new(library),
        };
        let session = Arc::new(Session::open(deps, HostMode::App).unwrap());
        let commands = electronics(&sample, board);
        session.apply(ChangeRequest { actor: Actor::User, base_revision: None, commands, label: None }).unwrap();
        let heard = Arc::<Mutex<Vec<RoutingReport>>>::default();
        let (own, router) = (Arc::clone(&heard), Arc::new(FakeRouter::new(router)));
        let jobs = RoutingJobs::new(Arc::clone(&session), router.clone(), move |report| {
            own.lock().unwrap().push(report.clone());
        });
        Self { session, board: id, jobs, router, heard }
    }

    /// Jobs that end after this time.
    pub fn quick_jobs(&self, longest: Duration) -> RoutingJobs {
        RoutingJobs::new(Arc::clone(&self.session), self.router.clone(), |_| {}).ending_after(longest)
    }

    pub fn request(&self) -> RouteRequest {
        let base_revision = Some(self.session.snapshot().revision);
        RouteRequest { actor: Actor::Agent, base_revision, board: self.board, nets: None }
    }

    pub fn start(&self) -> RoutingReport {
        self.jobs.start(self.request()).unwrap()
    }

    /// From its start to its end.
    pub fn route(&self) -> RoutingReport {
        let job = self.start().job;
        let end = self.jobs.wait(job, SOON).unwrap();
        assert!(end.state.is_over(), "{end:?}");
        end
    }

    pub fn user(&self, commands: Vec<Command>) -> Result<ChangeOutcome, SessionError> {
        self.session.apply(ChangeRequest { actor: Actor::User, base_revision: None, commands, label: None })
    }

    /// What the window would have been told.
    pub fn heard(&self) -> Vec<RoutingReport> {
        self.heard.lock().unwrap().clone()
    }

    /// Tracks and vias.
    pub fn laid(&self) -> (usize, usize) {
        let state = self.session.view().board(self.board).unwrap();
        (state.board.tracks.len(), state.board.vias.len())
    }
}

/// `A` from R1 to R2 and from R2 to R3, 2 mm below the pads.
pub const FIRST_HALF: &str = "(wire (path L1 2000 -158250 0 -158250 -20000 -58250 -20000 -58250 0))";
pub const SECOND_HALF: &str = "(wire (path L1 2000 -58250 -20000 41750 -20000 41750 0))";
/// `B` from R1 to R3, 2 mm above the pads.
pub const OTHER_NET: &str = "(wire (path L1 2000 -141750 0 -141750 20000 -41750 20000 58250 20000 58250 0)) (wire (path L1 2000 -41750 20000 -41750 0))";

/// What the router writes when it has laid these pieces of `A` and `B`.
pub fn round(a: &[&str], b: &[&str], open: usize) -> Round {
    testing::round(&[("N1", a), ("N2", b)], open)
}
