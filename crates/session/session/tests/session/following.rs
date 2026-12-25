//! The board follows its schematic within the same step (D42).

use std::sync::Arc;

use allsmith_doc_model::{Command, Project};
use allsmith_electronics_model::{
    CircuitEdit, CopperLayer, Point,
    testing::{Sample, track},
};
use allsmith_session::{Actor, ChangedItem, testing::samples::electronics};

use crate::common::Rig;

#[test]
fn t_session_20_a_change_of_the_schematic_and_what_follows_on_the_board_are_one_step() {
    let sample = Sample::new().with("R", &["R1", "R2"]).connect("MID", &[("R1", "2"), ("R2", "1")]);
    let mut board = sample.board();
    board.tracks = track("MID", CopperLayer::FRONT, &[Point::um(10_825, 15_000), Point::um(19_175, 15_000)]);
    let (circuit, board_id, second) = (sample.circuit.id, board.id, sample.id_of("R2"));
    let new = sample.component("R", "R3");
    let rig = Rig::app();
    rig.user(electronics(&sample, board)).unwrap();

    let (wires, labels, supplies, texts) = Default::default();
    let deleted = CircuitEdit::Delete { components: vec![second], wires, labels, supplies, texts };
    let renamed = CircuitEdit::RenameNet { from: "MID".into(), to: "SENSE".into(), joins: false };
    let cases = [
        ("a new component", CircuitEdit::AddComponent { component: new }, (3, 2, "MID")),
        ("a component gone", deleted, (1, 1, "MID")),
        ("a net with another name", renamed, (2, 2, "SENSE")),
    ];
    for (name, edit, expected) in cases {
        let before: Arc<Project> = Arc::clone(&rig.session.snapshot().project);
        let outcome = rig.user(vec![Command::EditCircuit { circuit, edits: vec![edit] }]).unwrap();
        assert_eq!(outcome.changed, [ChangedItem::Circuit(circuit), ChangedItem::Board(board_id)], "{name}");
        let state = rig.session.view().board(board_id).unwrap();
        let net = state.board.tracks[0].net.as_ref().unwrap().to_string();
        assert_eq!((state.footprints.len(), state.board.placements.len(), &*net), expected, "{name}");
        rig.session.undo(Actor::User, None).unwrap();
        assert_eq!(rig.session.snapshot().project, before, "{name}");
    }
}
