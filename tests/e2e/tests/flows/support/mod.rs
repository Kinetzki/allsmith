//! A session on the real storage and the real geometry worker.
#![allow(dead_code)]

pub mod agent;
pub mod divider;
pub mod filter;
pub mod kicad_simulator;
#[path = "../../../../../crates/drawings/drawing-exporter/tests/exporter/pdf_reader.rs"]
pub mod pdf_reader;
pub mod programs;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use allsmith_doc_model::{CircuitId, Command, Feature, FeatureId, FeatureKind, PartId, ShapeRef};
use allsmith_kernel_client::KernelClient;
use allsmith_kernel_proto::{BodyTopology, EdgeInfo, Kernel};
use allsmith_part_library::{KicadShapes, PartLibrary, Places};
use allsmith_project_store::FolderRepository;
use allsmith_session::{
    Actor, ChangeOutcome, ChangeRequest, DraftRequest, HostMode, Session, SessionDeps, SessionError,
    testing::samples::BoxPart,
};
use serde_json::Value;

pub fn open(folder: &Path, host: HostMode) -> Session {
    open_with(folder, host, Arc::new(real_kernel()), KicadShapes::installed())
}

pub fn real_kernel() -> KernelClient {
    KernelClient::new(built("kernel-worker"))
}

pub fn open_with(folder: &Path, host: HostMode, kernel: Arc<dyn Kernel>, shapes: KicadShapes) -> Session {
    let repository = Arc::new(FolderRepository::open(folder).unwrap());
    let shipped = built("cad-mcp").with_file_name("library/kicad.parts");
    let library = Arc::new(PartLibrary::new(Places { shipped, own: None, shapes }));
    Session::open(SessionDeps { kernel, repository, library }, host).unwrap()
}

/// A program of this workspace. Cargo builds only the tests' own programs by itself.
pub fn built(program: &str) -> PathBuf {
    let test = std::env::current_exe().unwrap();
    let path = test.ancestors().nth(2).unwrap().join(program).with_extension("exe");
    assert!(path.is_file(), "{} is missing; run `cargo build -p {program}`", path.display());
    path
}

pub fn user(session: &Session, commands: Vec<Command>) -> Result<ChangeOutcome, SessionError> {
    session.apply(ChangeRequest { actor: Actor::User, base_revision: None, commands, label: None })
}

pub fn draft(session: &Session, circuit: CircuitId, steps: Value) {
    let steps = serde_json::from_value(steps).unwrap();
    session.draft(DraftRequest { actor: Actor::User, base_revision: None, circuit, steps, label: None }).unwrap();
}

pub fn add(part: PartId, kind: FeatureKind) -> (FeatureId, Command) {
    let feature = Feature::new(kind);
    (feature.id, Command::AddFeature { part, feature, after: None })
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

/// The part's only body.
pub fn body(session: &Session, part: PartId) -> BodyTopology {
    let topology = session.view().topology(part).unwrap();
    assert_eq!(topology.bodies.len(), 1);
    topology.bodies[0].clone()
}

/// What a click on the only edge that fits would select.
pub fn edge(session: &Session, part: PartId, fits: impl Fn(&EdgeInfo) -> bool) -> ShapeRef {
    let body = body(session, part);
    let found: Vec<_> = body.edges.iter().filter(|edge| fits(edge)).collect();
    assert_eq!(found.len(), 1, "{found:?}");
    found[0].reference.clone()
}

/// The upper edge along X at y = 0.
pub fn is_front_top(edge: &EdgeInfo, top: f64) -> bool {
    [edge.start, edge.end].iter().all(|[_, y, z]| y.abs() < 1e-6 && (z - top).abs() < 1e-6)
}

pub fn wait_until(what: &str, longest: Duration, is_done: impl Fn() -> bool) {
    let end = Instant::now() + longest;
    while !is_done() {
        assert!(Instant::now() < end, "{what} takes longer than {longest:?}");
        thread::sleep(Duration::from_millis(10));
    }
}

/// Whether one of the lines goes through both points, to within a hundredth of a millimetre.
pub fn has_line(lines: &[Vec<[f64; 2]>], ends: [[f64; 2]; 2]) -> bool {
    let is_near = |a: &[f64; 2], b: &[f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) < 0.01;
    lines.iter().any(|line| ends.iter().all(|end| line.iter().any(|point| is_near(point, end))))
}

#[track_caller]
pub fn assert_near(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-6 * expected.abs().max(1.0), "{actual} should be {expected}");
}
