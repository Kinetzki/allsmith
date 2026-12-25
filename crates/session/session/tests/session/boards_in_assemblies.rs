//! Boards that stand in assemblies and follow the sketch of a part.

use std::sync::Arc;

use allsmith_doc_model::{
    AssemblyId, Command, EntityId, FeatureKind, Instance, InstanceId, Member, Point2, SketchEdit, SketchGeometry,
    Transform,
};
use allsmith_electronics_model::{Board, BoardEdit, BoardId, BoardOutline, Bounds, testing::Sample};
use allsmith_electronics_state::Outline;
use allsmith_session::{
    Actor, ChangeOutcome, ChangedItem, CheckedItem, ErrorCode, SessionError,
    testing::samples::{BoxPart, electronics},
};

use crate::common::{Rig, code};

struct Bench {
    rig: Rig,
    case: BoxPart,
    board: BoardId,
}

impl Bench {
    /// A case of 50 by 30 mm, and a board without an outline.
    fn new() -> Self {
        let rig = Rig::app();
        let case = rig.add_box("Case", [50.0, 30.0, 10.0]);
        let board = Board::new(BoardId::new(), "Lamp", None);
        let id = board.id;
        rig.user(vec![Command::AddBoard { board: Arc::new(board) }]).unwrap();
        Self { rig, case, board: id }
    }

    fn follow_the_case(&self) -> Result<ChangeOutcome, SessionError> {
        let outline = BoardOutline::Sketch { part: self.case.part, sketch: self.case.sketch };
        let edits = vec![BoardEdit::SetOutline { outline }];
        self.rig.user(vec![Command::EditBoard { board: self.board, edits }])
    }

    fn sketch(&self, edit: SketchEdit) -> Result<ChangeOutcome, SessionError> {
        self.rig.user(vec![Command::EditSketch { part: self.case.part, sketch: self.case.sketch, edits: vec![edit] }])
    }

    /// The points or lines of the case's sketch, in the order in which they were drawn.
    fn drawn(&self, is_wanted: fn(&SketchGeometry) -> bool) -> Vec<EntityId> {
        let project = self.rig.session.snapshot().project.clone();
        let part = project.part(self.case.part).unwrap();
        let feature = part.features.iter().find(|feature| feature.id == self.case.sketch).unwrap();
        let FeatureKind::Sketch { sketch } = &feature.kind else { panic!("it is a sketch") };
        sketch.entities.iter().filter(|entity| is_wanted(&entity.geometry)).map(|entity| entity.id).collect()
    }

    fn drag(&self, corner: usize, to: Point2) -> Result<ChangeOutcome, SessionError> {
        let point = self.drawn(|geometry| matches!(geometry, SketchGeometry::Point { .. }))[corner];
        self.sketch(SketchEdit::MovePoint { point, to })
    }

    /// The size of the board, or why it has no outline.
    fn size(&self) -> Result<[f64; 2], String> {
        match &self.rig.session.view().board(self.board).unwrap().outline {
            Outline::Closed { edge, .. } => {
                let bounds = Bounds::of(edge.iter().copied()).unwrap();
                Ok((bounds.max - bounds.min).mm())
            }
            Outline::Missing { reason } => Err(reason.clone()),
        }
    }

    fn size_of_case(&self) -> [f64; 2] {
        let topology = self.rig.session.view().topology(self.case.part).unwrap();
        let body = &topology.bodies[0];
        [body.bounds_max[0] - body.bounds_min[0], body.bounds_max[1] - body.bounds_min[1]]
    }
}

#[test]
fn a_board_and_a_part_made_from_one_sketch_change_together() {
    let bench = Bench::new();
    let outcome = bench.follow_the_case().unwrap();
    assert_eq!(outcome.changed, [ChangedItem::Board(bench.board)]);
    assert_eq!((bench.size().unwrap(), bench.size_of_case()), ([50.0, 30.0], [50.0, 30.0]));

    let before = bench.rig.session.snapshot().project.clone();
    let outcome = bench.drag(2, [60.0, 45.0]).unwrap();
    assert_eq!(outcome.changed, [ChangedItem::Part(bench.case.part), ChangedItem::Board(bench.board)]);
    assert_eq!((bench.size().unwrap(), bench.size_of_case()), ([60.0, 45.0], [60.0, 45.0]));
    bench.rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(bench.rig.session.snapshot().project, before, "one step takes both back");
    assert_eq!((bench.size().unwrap(), bench.size_of_case()), ([50.0, 30.0], [50.0, 30.0]));
}

#[test]
fn a_board_keeps_a_sketch_that_opens_but_cannot_choose_one() {
    let bench = Bench::new();
    let side = bench.drawn(|geometry| matches!(geometry, SketchGeometry::Line { .. }))[0];
    bench.follow_the_case().unwrap();
    let extrusion = Command::DeleteFeature { part: bench.case.part, feature: bench.case.extrude };
    bench.rig.user(vec![extrusion]).unwrap();
    bench.sketch(SketchEdit::RemoveEntity { entity: side }).unwrap();
    let reason = bench.size().unwrap_err();
    assert!(reason.contains("open"), "{reason}");
    let problems = bench.rig.session.view().settled_problems(CheckedItem::Board(bench.board)).unwrap().problems;
    let listed = problems.iter().find(|problem| problem.rule == "invalid_outline").unwrap();
    assert!(listed.text.contains(&reason), "{}", listed.text);
    assert_eq!(problems.iter().filter(|problem| problem.rule == "broken_link").count(), 0, "listed once");

    let none = vec![BoardEdit::SetOutline { outline: BoardOutline::None }];
    bench.rig.user(vec![Command::EditBoard { board: bench.board, edits: none }]).unwrap();
    let before = bench.rig.fingerprint();
    let refused = bench.follow_the_case().unwrap_err();
    assert_eq!(refused.code, ErrorCode::InvalidArgs);
    assert!(refused.message.contains("outline") && refused.message.contains(&reason), "{}", refused.message);
    assert_eq!(bench.rig.fingerprint(), before);
}

#[test]
fn a_board_with_a_deleted_part_opens_again_and_says_what_is_missing() {
    let bench = Bench::new();
    bench.follow_the_case().unwrap();
    let outcome = bench.rig.user(vec![Command::DeletePart { part: bench.case.part }]).unwrap();
    assert_eq!(outcome.changed, [ChangedItem::Part(bench.case.part), ChangedItem::Board(bench.board)]);
    let reason = bench.size().unwrap_err();
    assert_eq!(reason, "the part with its sketch was deleted");
    bench.rig.session.save().unwrap();
    let Bench { rig, case, board } = bench;
    let repository = rig.repository.clone();
    drop(rig);
    let rig = Rig::reopen(allsmith_session::HostMode::App, repository).unwrap();
    assert_eq!(Bench { rig, case, board }.size(), Err(reason));
}

#[test]
fn t_session_28_a_board_is_one_row_of_the_bill_and_marked_when_it_is_deleted() {
    let bench = Bench::new();
    let assembly = AssemblyId::new();
    let place = |member| {
        let id = InstanceId::new();
        let instance = Instance { id, name: String::new(), member, grounded: false, placement: Transform::IDENTITY };
        (id, Command::AddInstance { assembly, instance })
    };
    let (_, case) = place(Member::Part(bench.case.part));
    let (first, add_first) = place(Member::Board(bench.board));
    let (second, add_second) = place(Member::Board(bench.board));
    let add = Command::AddAssembly { id: assembly, name: "Lamp in a case".into() };
    let outcome = bench.rig.user(vec![add, case, add_first, add_second]).unwrap();
    assert_eq!(outcome.changed, [ChangedItem::Assembly(assembly)]);
    let rows = || bench.rig.session.view().bill_of_materials(assembly).unwrap();
    let shown: Vec<_> = rows().into_iter().map(|row| (row.member, row.name, row.quantity)).collect();
    let expected =
        [(Member::Part(bench.case.part), "Case".to_owned(), 1), (Member::Board(bench.board), "Lamp".to_owned(), 2)];
    assert_eq!(shown, expected);

    let outcome = bench.rig.user(vec![Command::DeleteBoard { board: bench.board }]).unwrap();
    assert_eq!(outcome.changed, [ChangedItem::Assembly(assembly), ChangedItem::Board(bench.board)]);
    let snapshot = bench.rig.session.snapshot();
    assert_eq!(snapshot.assemblies[&assembly].missing_parts, [first, second]);
    assert_eq!(rows().len(), 1);
    assert_eq!(code(bench.rig.session.view().board(bench.board)), ErrorCode::NotFound);
}

#[test]
fn t_elec_07_a_deleted_circuit_takes_its_board_along_and_marks_the_instance() {
    let rig = Rig::app();
    let sample = Sample::new().with("R", &["R1"]);
    let (circuit, board) = (sample.circuit.id, sample.board());
    let id = board.id;
    rig.user(electronics(&sample, board)).unwrap();
    let (assembly, instance) = (AssemblyId::new(), InstanceId::new());
    let member = Member::Board(id);
    let placement = Transform::IDENTITY;
    let instance = Instance { id: instance, name: String::new(), member, grounded: true, placement };
    let mark = instance.id;
    let add = Command::AddAssembly { id: assembly, name: "Lamp".into() };
    rig.user(vec![add, Command::AddInstance { assembly, instance }]).unwrap();
    let before = rig.session.snapshot().project.clone();

    let outcome = rig.user(vec![Command::DeleteCircuit { circuit }]).unwrap();
    let mut changed = outcome.changed;
    changed.sort_by_key(|item| format!("{item:?}"));
    assert_eq!(changed, [ChangedItem::Assembly(assembly), ChangedItem::Board(id), ChangedItem::Circuit(circuit)]);
    let after = rig.session.snapshot();
    assert_eq!((after.project.circuits.len(), after.project.boards.len()), (0, 0));
    assert_eq!(after.assemblies[&assembly].missing_parts, [mark]);
    assert_eq!(rig.session.view().assembly_scene(assembly).unwrap(), []);

    rig.session.undo(Actor::User, None).unwrap();
    let back = rig.session.snapshot();
    assert_eq!(back.project, before, "one step takes all of it back");
    assert_eq!(back.assemblies[&assembly].missing_parts, []);
}
