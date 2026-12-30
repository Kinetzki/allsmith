//! A board that stays as it is while the router works on it.

use std::sync::Arc;

use allsmith_doc_model::{BoardId, Command, ExportItem, FeatureKind, SketchEdit, SketchGeometry};
use allsmith_electronics_model::{
    BoardEdit, BoardOutline, CircuitEdit, CopperLayer, Point, Track,
    testing::{Sample, track},
};
use allsmith_session::{
    Actor, ChangeOutcome, ChangedItem, ErrorCode, HostMode, Reservation, SessionError,
    testing::samples::{BoxPart, electronics},
};

use crate::common::{Rig, add_part, code, resize};

/// R1 to R3 in a row, 10 mm apart, with `A` on their first pins and `B` on their second. The board follows the sketch
/// of a case.
struct Bench {
    rig: Rig,
    sample: Sample,
    case: BoxPart,
    board: BoardId,
}

impl Bench {
    fn new(host: HostMode) -> Self {
        let names = ["R1", "R2", "R3"];
        let sample = Sample::new().with("R", &names);
        let sample = sample.connect("A", &names.map(|name| (name, "1"))).connect("B", &names.map(|name| (name, "2")));
        let mut board = sample.board();
        let rig = Rig::new(host);
        let case = rig.add_box("Case", [50.0, 30.0, 10.0]);
        board.outline = BoardOutline::Sketch { part: case.part, sketch: case.sketch };
        let id = board.id;
        rig.user(electronics(&sample, board)).unwrap();
        Self { rig, sample, case, board: id }
    }

    fn reserve(&self, base_revision: Option<u64>) -> Result<Reservation, SessionError> {
        self.rig.session.reserve(Actor::Agent, base_revision, self.board)
    }

    fn edit(&self, edit: BoardEdit) -> Result<ChangeOutcome, SessionError> {
        self.rig.user(vec![Command::EditBoard { board: self.board, edits: vec![edit] }])
    }

    fn widen_the_case(&self) -> Result<ChangeOutcome, SessionError> {
        let project = self.rig.session.snapshot().project.clone();
        let part = project.part(self.case.part).unwrap();
        let drawn = part.features.iter().find(|feature| feature.id == self.case.sketch).unwrap();
        let FeatureKind::Sketch { sketch } = &drawn.kind else { panic!("it is a sketch") };
        let is_corner = |geometry: &SketchGeometry| matches!(geometry, SketchGeometry::Point { .. });
        let point = sketch.entities.iter().filter(|entity| is_corner(&entity.geometry)).nth(2).unwrap().id;
        let edits = vec![SketchEdit::MovePoint { point, to: [60.0, 40.0] }];
        self.rig.user(vec![Command::EditSketch { part: self.case.part, sketch: self.case.sketch, edits }])
    }

    fn tracks_on_the_board(&self) -> usize {
        self.rig.session.view().board(self.board).unwrap().board.tracks.len()
    }
}

/// Along the first pins of all three, below their second ones.
fn row() -> Vec<Track> {
    let [first, second, third] = [9_175, 19_175, 29_175].map(|x| Point::um(x, 15_000));
    let (left, right) = (Point::um(9_175, 13_000), Point::um(19_175, 13_000));
    let [far, end] = [Point::um(19_175, 13_000), Point::um(29_175, 13_000)];
    let lines = track("A", CopperLayer::FRONT, &[first, left, right, second]).into_iter();
    lines.chain(track("A", CopperLayer::FRONT, &[far, end, third])).map(Arc::unwrap_or_clone).collect()
}

#[test]
fn t_route_01_what_touches_the_board_waits_and_everything_else_goes_on() {
    let bench = Bench::new(HostMode::App);
    let reservation = bench.reserve(bench.rig.base()).unwrap();
    assert!(reservation.board().is_settled);
    let before = bench.rig.fingerprint();

    let circuit = bench.sample.circuit.id;
    let symbol = CircuitEdit::AddComponent { component: bench.sample.component("R", "R4") };
    let leave_out = Command::ChooseForExport { items: vec![ExportItem::Board(bench.board)], chosen: false };
    let refused = [
        ("a track", bench.edit(BoardEdit::Lay { tracks: row(), vias: Vec::new() })),
        ("a symbol", bench.rig.user(vec![Command::EditCircuit { circuit, edits: vec![symbol] }])),
        ("the outline's sketch", bench.widen_the_case()),
        ("whether it is exported with others", bench.rig.user(vec![leave_out])),
        ("the whole board", bench.rig.user(vec![Command::DeleteBoard { board: bench.board }])),
        ("its circuit", bench.rig.user(vec![Command::DeleteCircuit { circuit }])),
        ("an undo that reaches it", bench.rig.session.undo(Actor::User, None)),
    ];
    for (what, result) in refused {
        let error = result.unwrap_err();
        assert_eq!(error.code, ErrorCode::BoardBusy, "{what}");
        assert!(error.message.starts_with("the router is working on Main,"), "{what}: {error}");
    }
    assert_eq!(bench.rig.fingerprint(), before);
    assert_eq!(code(bench.reserve(bench.rig.base()).map(|_| ())), ErrorCode::RouterBusy);

    bench.rig.user(vec![add_part("Lid")]).unwrap();
    bench.rig.session.undo(Actor::User, None).unwrap();
    bench.rig.user(vec![resize(&bench.case, 12.0)]).expect("the case may grow higher around the board");

    drop(reservation);
    bench.edit(BoardEdit::Lay { tracks: row(), vias: Vec::new() }).unwrap();
    bench.widen_the_case().unwrap();
    bench.reserve(bench.rig.base()).unwrap();
}

#[test]
fn t_route_07_the_revision_counts_at_the_start_only() {
    let bench = Bench::new(HostMode::App);
    let old = bench.rig.base();
    bench.rig.user(vec![add_part("Lid")]).unwrap();
    assert_eq!(code(bench.reserve(old).map(|_| ())), ErrorCode::StaleRevision);
    assert_eq!(code(bench.reserve(None).map(|_| ())), ErrorCode::InvalidArgs);
    let other = BoardId::new();
    let unknown = bench.rig.session.reserve(Actor::Agent, bench.rig.base(), other);
    assert_eq!(code(unknown.map(|_| ())), ErrorCode::NotFound);

    let reservation = bench.reserve(bench.rig.base()).expect("nothing refused has kept the board");
    bench.rig.user(vec![add_part("Base")]).unwrap();
    let laid = reservation.lay("Route board", row(), Vec::new()).unwrap();
    assert_eq!(laid.outcome.revision, bench.rig.revision());
}

#[test]
fn t_seam_41_the_result_is_one_change_and_frees_the_board() {
    let bench = Bench::new(HostMode::Headless);
    let reservation = bench.reserve(bench.rig.base()).unwrap();
    let open = reservation.board().open_connections.len();
    let before = bench.rig.session.snapshot().project.clone();

    let laid = reservation.lay("Route board", row(), Vec::new()).unwrap();
    assert_eq!(laid.outcome.changed, [ChangedItem::Board(bench.board)]);
    assert!(laid.board.is_settled);
    assert_eq!((open, laid.board.open_connections.len()), (4, 2), "`A` is done, `B` is not");
    let undo = bench.rig.session.snapshot().undo.clone().unwrap();
    assert_eq!((undo.label.as_str(), undo.actor), ("Route board", Actor::Agent));
    assert!(bench.rig.repository.files().is_some_and(|files| format!("{files:?}").contains("tracks")));

    bench.rig.session.undo(Actor::User, None).expect("the board is free again");
    assert_eq!(bench.rig.session.snapshot().project, before);
}

#[test]
fn t_route_02_a_result_without_pieces_is_no_change() {
    let bench = Bench::new(HostMode::App);
    let before = bench.rig.fingerprint();
    let laid = bench.reserve(bench.rig.base()).unwrap().lay("Route board", Vec::new(), Vec::new()).unwrap();
    assert!(laid.outcome.changed.is_empty());
    assert_eq!(bench.rig.fingerprint(), before);
}

#[test]
fn t_route_04_the_session_takes_no_piece_that_breaks_a_rule() {
    let bench = Bench::new(HostMode::App);
    let across = track("A", CopperLayer::FRONT, &[Point::um(9_175, 15_000), Point::um(29_175, 15_000)]);
    let across = across.into_iter().map(Arc::unwrap_or_clone).collect();
    let result = bench.reserve(bench.rig.base()).unwrap().lay("Route board", across, Vec::new());
    assert_eq!(code(result), ErrorCode::RuleBroken, "it would run over the pads of `B`");
    assert_eq!(bench.tracks_on_the_board(), 0);
    bench.reserve(bench.rig.base()).expect("the board is free again");
}

#[test]
fn t_route_08_the_result_of_an_agent_that_was_locked_out_still_counts() {
    let bench = Bench::new(HostMode::App);
    let reservation = bench.reserve(bench.rig.base()).unwrap();
    bench.rig.session.admit_agents(false);
    assert_eq!(code(bench.rig.agent(bench.rig.base(), vec![add_part("Lid")])), ErrorCode::Cancelled);
    reservation.lay("Route board", row(), Vec::new()).unwrap();
    assert_eq!(bench.tracks_on_the_board(), row().len());
}

#[test]
fn t_shell_07_a_routing_job_counts_as_unsaved_work_until_the_project_is_closed() {
    let bench = Bench::new(HostMode::App);
    bench.rig.session.save().unwrap();
    assert!(!bench.rig.session.has_unsaved_work());
    let reservation = bench.reserve(bench.rig.base()).unwrap();
    assert!(bench.rig.session.has_unsaved_work());
    bench.rig.session.save().expect("the job does not keep the user from saving");

    bench.rig.session.close(true).unwrap();
    assert_eq!(code(reservation.lay("Route board", row(), Vec::new())), ErrorCode::Cancelled);
    assert_eq!(bench.tracks_on_the_board(), 0);
}
