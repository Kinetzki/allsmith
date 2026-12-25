//! Suggested places on a board, with the real placer.

use std::{collections::BTreeSet, sync::Arc};

use allsmith_doc_model::ComponentId;
use allsmith_electronics_model::{Board, BoardId, BoardOutline, Placement, Point, Shape, testing::Sample};
use allsmith_electronics_state::{BoardRule, FootprintOwner};
use allsmith_session::{Actor, ArrangeRequest, Arranged, ErrorCode, SessionError, testing::samples::electronics};

use crate::common::{Rig, code};

/// R1 to R4 on two nets. R4 has its place and is locked, the others lie beside the board.
struct Bench {
    rig: Rig,
    sample: Sample,
    board: BoardId,
    locked: Arc<Placement>,
}

impl Bench {
    fn new() -> Self {
        Self::with(|_| {})
    }

    fn with(adapt: impl FnOnce(&mut Board)) -> Self {
        let names = ["R1", "R2", "R3", "R4"];
        let sample = Sample::new().with("R", &names);
        let sample = sample.connect("A", &names.map(|name| (name, "1"))).connect("B", &names.map(|name| (name, "2")));
        let mut board = sample.board();
        board.placements.retain(|placement| placement.component == sample.id_of("R4"));
        Arc::make_mut(&mut board.placements[0]).locked = true;
        let locked = Arc::clone(&board.placements[0]);
        adapt(&mut board);
        let (rig, id) = (Rig::app(), board.id);
        rig.user(electronics(&sample, board)).unwrap();
        Self { rig, sample, board: id, locked }
    }

    fn arrange(&self, actor: Actor, chosen: Option<&[&str]>) -> Result<Arranged, SessionError> {
        let base_revision = Some(self.rig.session.snapshot().revision);
        let components = chosen.map(|names| names.iter().map(|name| self.sample.id_of(name)).collect());
        self.rig.session.arrange(ArrangeRequest { actor, base_revision, board: self.board, components })
    }

    fn placements(&self) -> Vec<Arc<Placement>> {
        self.rig.session.view().board(self.board).unwrap().board.placements.clone()
    }
}

#[test]
fn t_seam_43_a_suggested_placement_is_one_undo_step() {
    let bench = Bench::new();
    let before = bench.placements();
    let revision = bench.rig.session.snapshot().revision;
    let arranged = bench.arrange(Actor::Agent, None).unwrap();
    assert_eq!((arranged.placed, arranged.outcome.revision), (3, revision + 1));
    assert!(arranged.without_room.is_empty(), "{arranged:?}");
    let placements = bench.placements();
    assert_eq!(placements.len(), 4);
    assert!(placements.contains(&bench.locked), "{placements:?}");
    let problems = &bench.rig.session.view().settled_board(bench.board).unwrap().problems;
    assert!(problems.iter().all(|problem| problem.rule == BoardRule::UnconnectedItems), "{problems:?}");

    let step = bench.rig.session.snapshot().undo.clone().unwrap();
    assert_eq!((step.label.as_str(), step.actor), ("Suggest placement", Actor::Agent));
    bench.rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(bench.placements(), before);
    assert_eq!(bench.arrange(Actor::User, None).unwrap().placed, 3);
    assert_eq!(bench.placements(), placements, "the same board always gets the same suggestion");

    let revision = bench.rig.session.snapshot().revision;
    let nothing = bench.arrange(Actor::User, None).unwrap();
    assert_eq!((nothing.placed, nothing.outcome.revision), (0, revision), "everything has a place by now");
}

#[test]
fn only_the_chosen_components_get_a_place() {
    let bench = Bench::new();
    assert_eq!(bench.arrange(Actor::User, Some(&["R2", "R4"])).unwrap().placed, 1);
    let placed: BTreeSet<_> = bench.placements().iter().map(|placement| placement.component).collect();
    assert_eq!(placed, BTreeSet::from(["R2", "R4"].map(|name| bench.sample.id_of(name))));
    assert!(bench.placements().contains(&bench.locked));
    let unknown = ArrangeRequest {
        actor: Actor::User,
        base_revision: None,
        board: bench.board,
        components: Some([ComponentId::new()].into()),
    };
    assert_eq!(code(bench.rig.session.arrange(unknown)), ErrorCode::NotFound);
}

#[test]
fn whatever_finds_no_room_is_named_and_stays_beside_the_board() {
    let small = Shape::Rectangle { from: Point::ORIGIN, to: Point::um(1_000, 1_000) };
    let bench = Bench::with(|board| {
        board.placements.clear();
        board.outline = BoardOutline::Own { shapes: vec![small] };
    });
    let arranged = bench.arrange(Actor::User, None).unwrap();
    assert_eq!((arranged.placed, arranged.without_room.join(" ").as_str()), (0, "R1 R2 R3 R4"));
    assert!(bench.placements().is_empty());
    let state = bench.rig.session.view().board(bench.board).unwrap();
    let is_beside = |name: &str| {
        let owner = FootprintOwner::Component(bench.sample.id_of(name));
        state.footprints.iter().any(|placed| placed.owner == owner && !placed.is_placed)
    };
    assert!(["R1", "R2", "R3", "R4"].into_iter().all(is_beside));
}

#[test]
fn an_agent_needs_the_current_revision() {
    let bench = Bench::new();
    let request =
        |base_revision| ArrangeRequest { actor: Actor::Agent, base_revision, board: bench.board, components: None };
    assert_eq!(code(bench.rig.session.arrange(request(Some(0)))), ErrorCode::StaleRevision);
    assert_eq!(code(bench.rig.session.arrange(request(None))), ErrorCode::InvalidArgs);
    assert_eq!(bench.placements(), std::slice::from_ref(&bench.locked));
}
