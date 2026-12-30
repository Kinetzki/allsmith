//! Parts, assemblies and boards that follow named numbers (D141).

use std::sync::Arc;

use allsmith_doc_model::{
    AssemblyId, Command, ConstraintRule, Feature, FeatureKind, FrameRef, Instance, InstanceId, Joint, JointFrame,
    JointId, JointMotion, Member, NumberEdit, ShapeKind, ShapeRef, SketchConstraint, SketchEdit, Transform,
};
use allsmith_electronics_model::{Board, BoardEdit, BoardId, BoardOutline, Bounds};
use allsmith_electronics_state::Outline;
use allsmith_session::{Actor, ChangedItem, ErrorCode, testing::samples::BoxPart};

use crate::common::{Rig, add, cap, code, height, resize};

struct Bench {
    rig: Rig,
    case: BoxPart,
    lid: BoxPart,
    assembly: AssemblyId,
    lid_in_assembly: InstanceId,
    board: BoardId,
}

fn numbers(all: &[(&str, &str)]) -> Command {
    let set = |(name, formula): &(&str, &str)| NumberEdit::Set {
        name: (*name).to_owned(),
        formula: (*formula).to_owned(),
        note: None,
    };
    Command::EditNumbers { edits: all.iter().map(set).collect() }
}

/// Lets the height of a box follow a formula.
fn follow(part: &BoxPart, formula: &str) -> Command {
    let mut edit = resize(part, 1.0);
    if let Command::EditFeature { formulas, .. } = &mut edit {
        *formulas = Some([("distance".to_owned(), formula.to_owned())].into());
    }
    edit
}

/// Holds the outline of a box as a rectangle whose width follows a formula.
fn follow_in_width(part: &BoxPart, formula: &str) -> Command {
    let Command::AddFeature { feature: Feature { kind: FeatureKind::Sketch { sketch }, .. }, .. } = &part.commands[1]
    else {
        panic!("a box begins with its sketch")
    };
    let ids: Vec<_> = sketch.entities.iter().map(|entity| entity.id).collect();
    let rules = [
        ConstraintRule::Fixed { point: ids[0], at: [0.0, 0.0] },
        ConstraintRule::Horizontal { line: ids[4] },
        ConstraintRule::Vertical { line: ids[5] },
        ConstraintRule::Horizontal { line: ids[6] },
        ConstraintRule::Vertical { line: ids[7] },
    ];
    let width = ConstraintRule::HorizontalDistance { a: ids[0], b: ids[1], value: 1.0 };
    let width = SketchConstraint { formula: Some(formula.to_owned()), ..SketchConstraint::new(width) };
    let constraints = rules.map(SketchConstraint::new).into_iter().chain([width]);
    let edits = constraints.map(|constraint| SketchEdit::AddConstraint { constraint }).collect();
    Command::EditSketch { part: part.part, sketch: part.sketch, edits }
}

fn round_top(part: &BoxPart, formula: &str) -> Feature {
    let extrude = part.extrude;
    let name = format!("{extrude}/cap/end|{extrude}/side/1");
    let edges = vec![ShapeRef { kind: ShapeKind::Edge, name, neighbors: vec![] }];
    let formulas = [("radius".to_owned(), formula.to_owned())].into();
    Feature { formulas, ..Feature::new(FeatureKind::Fillet { edges, radius: 1.0 }) }
}

/// A case of 40 by 30 by 10 mm with a lid of 2 mm on it, and a board that has the outline of the case. They follow
/// `wall`, which is 2.
fn bench() -> Bench {
    let rig = Rig::app();
    rig.user(vec![numbers(&[("wall", "2"), ("unused", "1")])]).unwrap();
    let [case, lid] = ["Case", "Lid"].map(|name| rig.add_box(name, [40.0, 30.0, 10.0]));
    rig.user(vec![follow(&case, "5 * wall"), follow_in_width(&case, "20 * wall"), follow(&lid, "wall")]).unwrap();

    let assembly = AssemblyId::new();
    let instance = |part, grounded| {
        let (id, name, placement) = (InstanceId::new(), String::new(), Transform::IDENTITY);
        Instance { id, name, member: Member::Part(part), grounded, placement }
    };
    let (below, above) = (instance(case.part, true), instance(lid.part, false));
    let side = |instance: &Instance, shape| JointFrame { instance: instance.id, at: FrameRef::Shape { shape } };
    let joint = Joint {
        id: JointId::new(),
        name: String::new(),
        parent: side(&below, cap(case.extrude, "end")),
        child: side(&above, cap(lid.extrude, "start")),
        flip: true,
        motion: JointMotion::Rigid,
    };
    let lid_in_assembly = above.id;
    let board = Board::new(BoardId::new(), "Lamp", None);
    let id = board.id;
    let outline = BoardOutline::Sketch { part: case.part, sketch: case.sketch };
    rig.user(vec![
        Command::AddAssembly { id: assembly, name: "Box".into() },
        Command::AddInstance { assembly, instance: below },
        Command::AddInstance { assembly, instance: above },
        Command::AddJoint { assembly, joint },
        Command::AddBoard { board: Arc::new(board) },
        Command::EditBoard { board: id, edits: vec![BoardEdit::SetOutline { outline }] },
    ])
    .unwrap();
    Bench { rig, case, lid, assembly, lid_in_assembly, board: id }
}

impl Bench {
    /// How high the case and the lid are, where the lid lies, and how wide the board is.
    fn seen(&self) -> [f64; 4] {
        let session = &self.rig.session;
        let lies_at = session.snapshot().assemblies[&self.assembly].placements[&self.lid_in_assembly].translation[2];
        let Outline::Closed { edge, .. } = &session.view().board(self.board).unwrap().outline else {
            panic!("the board has an outline")
        };
        let bounds = Bounds::of(edge.iter().copied()).unwrap();
        let heights = [&self.case, &self.lid].map(|part| height(session, part.part));
        [heights[0], heights[1], lies_at, (bounds.max - bounds.min).mm()[0]]
    }

    fn parts(&self) -> [ChangedItem; 2] {
        let mut parts = [&self.case, &self.lid].map(|part| ChangedItem::Part(part.part));
        parts.sort();
        parts
    }
}

#[test]
fn t_session_111_all_that_follows_a_number_changes_in_one_step() {
    let bench = bench();
    let before = bench.rig.session.snapshot();
    assert_eq!(bench.seen(), [10.0, 2.0, 10.0, 40.0]);

    let outcome = bench.rig.user(vec![numbers(&[("wall", "3")])]).unwrap();
    assert_eq!(bench.seen(), [15.0, 3.0, 15.0, 60.0]);
    let [one, two] = bench.parts();
    let others = [ChangedItem::Assembly(bench.assembly), ChangedItem::Board(bench.board)];
    assert_eq!(outcome.changed, [ChangedItem::Project, one, two, others[0], others[1]]);
    let after = bench.rig.session.snapshot();
    assert_eq!((after.revision, &*after.undo.as_ref().unwrap().label), (before.revision + 1, "Edit numbers"));

    bench.rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(bench.rig.session.snapshot().project, before.project);
    assert_eq!(bench.seen(), [10.0, 2.0, 10.0, 40.0]);
}

#[test]
fn t_session_111_a_number_that_a_step_cannot_take_changes_nothing() {
    let bench = bench();
    let rounded = round_top(&bench.lid, "wall - 1.1");
    let fillet = rounded.id;
    bench.rig.user(vec![add(bench.lid.part, rounded)]).unwrap();
    let before = bench.rig.fingerprint();

    let refused = bench.rig.user(vec![numbers(&[("wall", "3")])]).unwrap_err();
    assert_eq!(refused.code, ErrorCode::BuildFailed);
    assert!(refused.message.contains("too large"), "{}", refused.message);
    assert_eq!(refused.details["feature"], serde_json::json!(fillet));
    let refused = bench.rig.user(vec![numbers(&[("wall", "0")])]).unwrap_err();
    assert_eq!(refused.code, ErrorCode::InvalidArgs);
    let stale = bench.rig.agent(Some(bench.rig.revision() - 1), vec![numbers(&[("wall", "2.1")])]);
    assert_eq!(code(stale), ErrorCode::StaleRevision);
    assert_eq!(bench.rig.fingerprint(), before);
}

#[test]
fn t_session_111_a_step_that_was_broken_before_does_not_hold_a_change_up() {
    let bench = bench();
    let rounded = round_top(&bench.case, "2 * wall");
    let fillet = rounded.id;
    bench.rig.user(vec![add(bench.case.part, rounded)]).unwrap();
    let flat = bench.rig.user(vec![resize(&bench.case, 7.0)]).unwrap();
    assert_eq!(flat.failures.iter().map(|failure| failure.feature).collect::<Vec<_>>(), [fillet]);

    let changed = bench.rig.user(vec![numbers(&[("wall", "2.5")])]).unwrap();
    assert_eq!(changed.failures.iter().map(|failure| failure.feature).collect::<Vec<_>>(), [fillet]);
    assert_eq!(bench.seen(), [7.0, 2.5, 7.0, 50.0]);
    assert!(bench.rig.user(vec![numbers(&[("wall", "1.5")])]).unwrap().failures.is_empty(), "it fits again");
}

#[test]
fn t_session_111_a_number_that_nothing_uses_builds_nothing() {
    let bench = bench();
    bench.rig.kernel.reset_counts();
    let outcome = bench.rig.user(vec![numbers(&[("unused", "5")])]).unwrap();
    assert_eq!((outcome.changed, bench.rig.kernel.calls()), (vec![ChangedItem::Project], 0));

    let outcome = bench.rig.user(vec![numbers(&[("wall", "4 / 2")])]).unwrap();
    assert_eq!((outcome.changed, bench.rig.kernel.calls()), (vec![ChangedItem::Project], 0), "the result is the same");
}
