//! A session on in-memory stand-ins, with shortcuts for the usual changes.
#![allow(dead_code)]

use std::{
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

use allsmith_doc_model::{Command, FeatureId, FeatureKind, PartId, PlaneRef, ShapeKind, ShapeRef};
use allsmith_electronics_model::testing::Sample;
use allsmith_session::{
    Actor, ChangeOutcome, ChangeRequest, ErrorCode, HostMode, Session, SessionDeps, SessionError, SessionEvent,
    testing::{
        FakeKernel, MemoryLibrary, MemoryRepository,
        samples::{BoxPart, box_part, extrude, sketch},
    },
};

pub struct Rig {
    pub kernel: Arc<FakeKernel>,
    pub repository: Arc<MemoryRepository>,
    pub library: Arc<MemoryLibrary>,
    pub session: Arc<Session>,
}

impl Rig {
    pub fn new(host: HostMode) -> Self {
        Self::reopen(host, Arc::new(MemoryRepository::new())).unwrap()
    }

    pub fn app() -> Self {
        Self::new(HostMode::App)
    }

    pub fn reopen(host: HostMode, repository: Arc<MemoryRepository>) -> Result<Self, SessionError> {
        let (kernel, library) = (Arc::new(FakeKernel::new()), library());
        let deps = SessionDeps { kernel: kernel.clone(), repository: repository.clone(), library: library.clone() };
        Ok(Self { session: Arc::new(Session::open(deps, host)?), kernel, repository, library })
    }

    pub fn user(&self, commands: Vec<Command>) -> Result<ChangeOutcome, SessionError> {
        self.session.apply(ChangeRequest { actor: Actor::User, base_revision: None, commands, label: None })
    }

    pub fn agent(&self, base: Option<u64>, commands: Vec<Command>) -> Result<ChangeOutcome, SessionError> {
        self.session.apply(ChangeRequest { actor: Actor::Agent, base_revision: base, commands, label: None })
    }

    /// A part with a box from the origin to `size`.
    pub fn add_box(&self, name: &str, size: [f64; 3]) -> BoxPart {
        let part = box_part(name, size);
        self.user(part.commands.clone()).unwrap();
        part
    }

    /// A second box, drawn on top of the first one's end cap.
    pub fn stack(&self, part: &BoxPart) -> (FeatureId, FeatureId) {
        let face = cap(part.extrude, "end");
        let on_top = sketch(PlaneRef::on(face), 5.0, 5.0);
        let tower = extrude(on_top.id, 5.0, Default::default());
        let ids = (on_top.id, tower.id);
        self.user(vec![add(part.part, on_top), add(part.part, tower)]).unwrap();
        ids
    }

    pub fn revision(&self) -> u64 {
        self.session.snapshot().revision
    }

    /// What an agent sends that has just read the project.
    pub fn base(&self) -> Option<u64> {
        Some(self.revision())
    }

    /// Everything a refused change must leave alone.
    pub fn fingerprint(&self) -> String {
        let snapshot = serde_json::to_string(&*self.session.snapshot()).unwrap();
        format!("{snapshot} {:?} {:?}", self.repository.files(), self.repository.journal())
    }

    pub fn events(&self) -> Arc<Mutex<Vec<SessionEvent>>> {
        let events = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&events);
        self.session.subscribe(Box::new(move |event| seen.lock().unwrap().push(event.clone())));
        events
    }
}

/// Offers the parts of the sample circuit.
pub fn library() -> Arc<MemoryLibrary> {
    let Sample { symbols, footprints, .. } = Sample::new();
    let symbols = symbols.into_iter().map(Arc::unwrap_or_clone);
    Arc::new(MemoryLibrary::new(symbols, footprints.into_iter().map(Arc::unwrap_or_clone)))
}

pub fn add(part: PartId, feature: allsmith_doc_model::Feature) -> Command {
    Command::AddFeature { part, feature, after: None }
}

pub fn add_part(name: &str) -> Command {
    Command::AddPart { id: PartId::new(), name: name.into() }
}

pub fn resize(part: &BoxPart, height: f64) -> Command {
    let kind = FeatureKind::Extrude {
        sketch: part.sketch,
        distance: height,
        direction: Default::default(),
        until: None,
        other_side: None,
        operation: Default::default(),
    };
    Command::EditFeature { part: part.part, feature: part.extrude, kind, formulas: None }
}

pub fn cap(extrude: FeatureId, end: &str) -> ShapeRef {
    ShapeRef { kind: ShapeKind::Face, name: format!("{extrude}/cap/{end}"), neighbors: vec![] }
}

#[track_caller]
pub fn code<T: std::fmt::Debug>(result: Result<T, SessionError>) -> ErrorCode {
    result.unwrap_err().code
}

/// For what is done in the background.
#[track_caller]
pub fn wait_until(is_done: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !is_done() {
        assert!(Instant::now() < end, "it never comes");
        thread::sleep(Duration::from_millis(2));
    }
}

/// The top of the part's highest body.
pub fn height(session: &Session, part: PartId) -> f64 {
    let topology = session.view().topology(part).unwrap();
    topology.bodies.iter().map(|body| body.bounds_max[2]).fold(0.0, f64::max)
}
