//! Board tools through the session (D146).

use std::sync::Arc;

use allsmith_doc_model::BoardId;
use allsmith_electronics_model::{
    Board, CopperLayer, Length, Placement, Point,
    testing::{Sample, track},
};
use allsmith_session::{
    Actor, AlignTo, Along, BoardTool, BoardToolRequest, BoardWork, ErrorCode, SessionError,
    testing::samples::electronics,
};
use serde_json::json;

use crate::common::{Rig, code};

/// R1 to R3 in a row at 10, 20 and 30 mm. R3 stands 5 mm lower than the others.
struct Bench {
    rig: Rig,
    sample: Sample,
    board: BoardId,
}

impl Bench {
    fn new() -> Self {
        Self::with(|_| {})
    }

    fn with(adapt: impl FnOnce(&mut Board)) -> Self {
        let sample = Sample::new().with("R", &["R1", "R2", "R3"]);
        let mut board = sample.board();
        Arc::make_mut(&mut board.placements[2]).at = Point::um(30_000, 10_000);
        adapt(&mut board);
        let (rig, id) = (Rig::app(), board.id);
        rig.user(electronics(&sample, board)).unwrap();
        Self { rig, sample, board: id }
    }

    fn request(&self, tool: BoardTool) -> BoardToolRequest {
        BoardToolRequest { actor: Actor::User, base_revision: None, board: self.board, tool }
    }

    fn used(&self, tool: BoardTool) -> Result<BoardWork, SessionError> {
        self.rig.session.use_board_tool(self.request(tool))
    }

    fn placements(&self) -> Vec<Arc<Placement>> {
        self.rig.session.view().board(self.board).unwrap().board.placements.clone()
    }

    fn at(&self, reference: &str) -> Point {
        let id = self.sample.id_of(reference);
        self.placements().iter().find(|placement| placement.component == id).unwrap().at
    }

    fn item(&self, reference: &str) -> String {
        format!("component:{}", self.sample.id_of(reference))
    }
}

fn align(references: &[&str], to: AlignTo) -> BoardTool {
    BoardTool::Align { components: references.iter().map(|name| (*name).to_owned()).collect(), to }
}

#[test]
fn t_session_124_a_board_tool_is_one_undo_step_and_tells_what_it_did() {
    let bench = Bench::with(|board| Arc::make_mut(&mut board.placements[1]).locked = true);
    let (before, revision) = (bench.placements(), bench.rig.revision());
    let work = bench.used(align(&["R1", "R2", "R3"], AlignTo::Column)).unwrap();
    assert_eq!((work.outcome.revision, bench.rig.revision()), (revision + 1, revision + 1));
    assert_eq!((bench.at("R1"), bench.at("R3")), (Point::um(20_000, 15_000), Point::um(20_000, 10_000)));
    assert_eq!(work.done, [bench.item("R1"), bench.item("R3")]);
    let [locked] = &work.left_out[..] else { panic!("{work:?}") };
    assert_eq!((&locked.items, locked.what.as_str()), (&vec![bench.item("R2")], "R2"));
    let [overlap] = &work.to_check[..] else { panic!("{work:?}") };
    assert_eq!((&overlap.items, overlap.reason.as_str()), (&vec![bench.item("R1"), bench.item("R2")], "overlap"));
    assert!(work.not_judged.is_empty(), "{work:?}");

    assert_eq!(bench.rig.session.snapshot().undo.as_ref().unwrap().label, "Align components");
    bench.rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(bench.placements(), before);
}

#[test]
fn t_session_124_without_anything_to_do_there_is_no_undo_step() {
    let bench = Bench::new();
    let before = bench.rig.fingerprint();
    let work = bench.used(align(&["R1", "R2"], AlignTo::Row)).unwrap();
    assert_eq!((work.outcome.revision, work.outcome.changed), (bench.rig.revision(), vec![]));
    assert_eq!((work.done, work.left_out, work.to_check), (vec![], vec![], vec![]));
    assert_eq!(bench.rig.fingerprint(), before);
}

#[test]
fn t_session_124_what_is_refused_changes_nothing() {
    let bench = Bench::new();
    let before = bench.rig.fingerprint();
    let refused = |tool| {
        let error = bench.used(tool).unwrap_err();
        (error.code, error.message, error.details)
    };
    let unknown = refused(align(&["R1", "R9"], AlignTo::Left));
    let details = json!({ "what": "component", "id": "R9" });
    assert_eq!(unknown, (ErrorCode::NotFound, "R9 is not on this board".to_owned(), details));
    let alone = refused(align(&["R1"], AlignTo::Left));
    assert_eq!((alone.0, alone.2), (ErrorCode::InvalidArgs, json!({ "field": "components" })));
    let no_net = refused(BoardTool::CleanUp { nets: vec!["GND".into()] });
    assert_eq!((no_net.0, no_net.2), (ErrorCode::NotFound, json!({ "what": "net", "id": "GND" })));
    let components = vec!["R1".into(), "R2".into()];
    let no_gap = refused(BoardTool::Spread { components, along: Along::X, gap: Some(Length::from_um(-1)) });
    assert_eq!((no_gap.0, no_gap.2), (ErrorCode::InvalidArgs, json!({ "field": "gap" })));

    let tool = || align(&["R1", "R3"], AlignTo::Left);
    let use_it = |request| code(bench.rig.session.use_board_tool(request));
    assert_eq!(use_it(BoardToolRequest { board: BoardId::new(), ..bench.request(tool()) }), ErrorCode::NotFound);
    let agent = |base_revision| BoardToolRequest { actor: Actor::Agent, base_revision, ..bench.request(tool()) };
    assert_eq!(use_it(agent(Some(bench.rig.revision() - 1))), ErrorCode::StaleRevision);
    assert_eq!(use_it(agent(None)), ErrorCode::InvalidArgs);
    let reservation = bench.rig.session.reserve(Actor::User, None, bench.board).unwrap();
    assert_eq!(use_it(bench.request(tool())), ErrorCode::BoardBusy);
    drop(reservation);
    assert_eq!(bench.rig.fingerprint(), before);
    bench.rig.session.use_board_tool(agent(bench.rig.base())).unwrap();
}

#[test]
fn t_session_124_several_tools_of_a_script_are_one_undo_step() {
    let bench = Bench::new();
    let (before, base) = (bench.placements(), bench.rig.revision());
    let ((), outcome) = bench
        .rig
        .session
        .transaction(Actor::Agent, Some(base), "Make a block", |script| {
            let work = script.use_board_tool(bench.board, &align(&["R1", "R2", "R3"], AlignTo::Column))?;
            assert_eq!((work.outcome.revision, work.done.len()), (base, 2), "R2 stands half-way");
            let components = vec!["R1".into(), "R2".into(), "R3".into()];
            let gap = Some(Length::from_um(1_000));
            script.use_board_tool(bench.board, &BoardTool::Spread { components, along: Along::Y, gap })?;
            Ok(())
        })
        .unwrap();
    assert_eq!(outcome.revision, base + 1);
    // Their courtyards are 1.46 mm high.
    let places = ["R1", "R2", "R3"].map(|reference| bench.at(reference));
    assert_eq!(places, [15_000, 12_540, 10_080].map(|y| Point::um(20_000, y)));
    bench.rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(bench.placements(), before);
}

#[test]
fn t_session_124_the_figures_are_those_of_the_present_board() {
    let bench = Bench::with(|board| {
        board.tracks = track("A", CopperLayer::FRONT, &[Point::um(5_000, 5_000), Point::um(9_000, 5_000)]);
    });
    let view = bench.rig.session.view();
    let figures = view.board_figures(bench.board).unwrap();
    assert_eq!((figures.components.front, figures.tracks.length), (3, Length::from_um(4_000)));
    assert_eq!(figures.area, Some(1_500.0));
    assert_eq!(code(view.board_figures(BoardId::new())), ErrorCode::NotFound);
}
