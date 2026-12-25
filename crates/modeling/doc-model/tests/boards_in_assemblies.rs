//! Boards as members of assemblies, and boards that follow a sketch.

mod common;

use std::sync::Arc;

use allsmith_doc_model::{
    files::{from_files, to_files},
    *,
};
use allsmith_electronics_model::{BoardEdit, BoardOutline, Shape};
use common::*;
use serde_json::{Value, json};
use uuid::Uuid;

fn instance(member: Member) -> Instance {
    Instance { id: InstanceId::new(), name: String::new(), member, grounded: false, placement: Transform::IDENTITY }
}

fn add(member: Member) -> Command {
    Command::AddInstance { assembly: ASSEMBLY, instance: instance(member) }
}

fn on_the_board(board: BoardId, name: &str) -> FrameRef {
    let shape = ShapeRef { kind: ShapeKind::Face, name: format!("{board}/{name}"), neighbors: vec![] };
    FrameRef::Shape { shape }
}

fn join(child: InstanceId, at: FrameRef) -> Command {
    let parent = JointFrame { instance: InstanceId(Uuid::from_u128(0x2101)), at: FrameRef::Origin };
    let joint = Joint {
        id: JointId::new(),
        name: String::new(),
        parent,
        child: JointFrame { instance: child, at },
        flip: false,
        motion: JointMotion::Rigid,
    };
    Command::AddJoint { assembly: ASSEMBLY, joint }
}

#[test]
fn a_board_is_placed_and_saved_like_a_part() {
    let project = electronic_project();
    let board = project.boards[0].id;
    let project = apply(&project, &add(Member::Board(board))).unwrap();
    let project = apply(&project, &add(Member::Board(board))).unwrap();
    let names: Vec<_> = project.assemblies[0].instances.iter().rev().take(2).map(|instance| &*instance.name).collect();
    let name = &project.boards[0].name;
    assert_eq!(names, [format!("{name} 2"), format!("{name} 1")]);
    assert_eq!(project.name_of(Member::Board(board)), Some(&**name));

    let files = to_files(&project);
    assert_eq!(from_files(&files).unwrap(), project);
    let written: Value = serde_json::from_str(&files[&format!("assemblies/{ASSEMBLY}.json")]).unwrap();
    let instances = written["instances"].as_array().unwrap();
    assert_eq!((&instances[0]["part"], instances[0].get("board")), (&json!(PART), None));
    let last = instances.last().unwrap();
    assert_eq!((&last["board"], last.get("part")), (&json!(board), None));
}

#[test]
fn an_instance_is_either_a_part_or_a_board() {
    let read = |instance: Value| serde_json::from_value::<Instance>(instance).map_err(|error| error.to_string());
    let id = BoardId::new();
    assert_eq!(read(json!({ "part": PART })).unwrap().member, Member::Part(PART));
    assert_eq!(read(json!({ "board": id, "name": "Lamp" })).unwrap().member, Member::Board(id));
    for (instance, expected) in [
        (json!({ "name": "Lamp" }), "missing field `part` or `board`"),
        (json!({ "part": PART, "board": id }), "a `part` or a `board`, not both"),
        (json!({ "part": PART, "color": "red" }), "unknown field `color`"),
        (json!({ "board": "the lamp" }), "UUID"),
    ] {
        let refused = read(instance.clone()).unwrap_err();
        assert!(refused.contains(expected), "{instance}: {refused}");
    }
}

#[test]
fn a_joint_uses_only_shapes_of_its_own_board() {
    let project = electronic_project();
    let board = project.boards[0].id;
    let Command::AddInstance { instance, .. } = add(Member::Board(board)) else { unreachable!() };
    let child = instance.id;
    let project = apply(&project, &Command::AddInstance { assembly: ASSEMBLY, instance }).unwrap();
    apply(&project, &join(child, on_the_board(board, "cap/end"))).unwrap();
    apply(&project, &join(child, FrameRef::Origin)).unwrap();
    let foreign = apply(&project, &join(child, on_the_board(BoardId::new(), "cap/end")));
    assert!(matches!(foreign, Err(DocError::InvalidArgs { field, .. }) if field == "joint.child.at.shape"));
    let part = apply(&project, &join(child, FrameRef::Shape { shape: face(3) }));
    assert!(matches!(part, Err(DocError::InvalidArgs { .. })), "a face of a part");

    let missing = apply(&project, &add(Member::Board(BoardId::new())));
    assert!(matches!(missing, Err(DocError::NotFound { what: "board", .. })));
}

#[test]
fn a_deleted_board_leaves_its_instance_and_joints_behind() {
    let project = electronic_project();
    let (board, circuit) = (project.boards[0].id, project.circuits[0].id);
    let placed = instance(Member::Board(board));
    let child = placed.id;
    let project = apply(&project, &Command::AddInstance { assembly: ASSEMBLY, instance: placed }).unwrap();
    let project = apply(&project, &join(child, on_the_board(board, "cap/end"))).unwrap();
    for command in [Command::DeleteBoard { board }, Command::DeleteCircuit { circuit }] {
        let after = apply(&project, &command).unwrap();
        assert_eq!(after.assemblies, project.assemblies, "{command:?}");
        assert_eq!(after.name_of(Member::Board(board)), None);
        assert_eq!(from_files(&to_files(&after)).unwrap(), after, "it opens again");
    }
}

#[test]
fn a_board_can_only_follow_a_sketch_that_is_there() {
    let project = electronic_project();
    let board = project.boards[0].id;
    let follow = |project: &Project, part, sketch| {
        let outline = BoardOutline::Sketch { part, sketch };
        apply(project, &Command::EditBoard { board, edits: vec![BoardEdit::SetOutline { outline }] })
    };
    let missing = |result, what: &str| matches!(result, Err(DocError::NotFound { what: found, .. }) if found == what);
    assert!(missing(follow(&project, PartId::new(), feature_id(SKETCH)), "part"));
    assert!(missing(follow(&project, PART, feature_id(0xdead)), "feature"));
    let refused = follow(&project, PART, feature_id(EXTRUDE)).unwrap_err();
    assert_eq!(refused.to_string(), "invalid value for edits[0].outline.sketch: must be a sketch");

    let project = follow(&project, PART, feature_id(SKETCH)).unwrap();
    assert_eq!(from_files(&to_files(&project)).unwrap(), project);
}

#[test]
fn a_new_board_is_held_to_the_same() {
    let project = full_project();
    let mut board = allsmith_electronics_model::Board::new(BoardId::new(), "Plate", None);
    board.outline = BoardOutline::Sketch { part: PART, sketch: feature_id(EXTRUDE) };
    let refused = apply(&project, &Command::AddBoard { board: Arc::new(board.clone()) }).unwrap_err();
    assert_eq!(refused.to_string(), "invalid value for board.outline.sketch: must be a sketch");
    board.outline = BoardOutline::Sketch { part: PART, sketch: feature_id(SKETCH) };
    apply(&project, &Command::AddBoard { board: Arc::new(board) }).unwrap();
}

#[test]
fn t_doc_12_an_outline_without_its_sketch_is_kept() {
    let project = electronic_project();
    let board = project.boards[0].id;
    let outline = BoardOutline::Sketch { part: PART, sketch: feature_id(SKETCH) };
    let edits = vec![BoardEdit::SetOutline { outline: outline.clone() }];
    let project = apply(&project, &Command::EditBoard { board, edits }).unwrap();
    let deletions =
        [Command::DeleteFeature { part: PART, feature: feature_id(SKETCH) }, Command::DeletePart { part: PART }];
    for command in deletions {
        let after = apply(&project, &command).unwrap();
        let opened = from_files(&to_files(&after)).unwrap();
        assert_eq!((opened.boards[0].outline.clone(), &opened), (outline.clone(), &after));
        let moved = BoardEdit::SetOutline { outline: BoardOutline::Own { shapes: vec![square()] } };
        apply(&opened, &Command::EditBoard { board, edits: vec![moved] }).expect("another outline can take its place");
    }
}

fn square() -> Shape {
    let at = |value: i64| allsmith_electronics_model::Point::um(value, value);
    Shape::Rectangle { from: at(0), to: at(10_000) }
}
