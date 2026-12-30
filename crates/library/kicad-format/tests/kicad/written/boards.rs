//! T-KICAD-05: boards that are read again.

use allsmith_electronics_model::{CopperLayer, NamedClass, NetClass, Point, Quantity, testing::track};
use allsmith_electronics_state::BoardState;
use allsmith_kicad_format::{SaveError, SavedProject, write_project};

use super::{
    alike::assert_alike,
    board_form,
    samples::{every_item, every_layer_used, own_rules, small, small_circuit, turned},
    support::{file, losses, name, read_again, settled, summary},
};
use crate::boards::{kicad::Demos, ours};

/// Saves the board, reads it again and compares.
#[track_caller]
fn assert_comes_back(what: &str, state: &BoardState) -> SavedProject {
    let saved = write_project(&state.board.name, None, Some(state), &[]).unwrap();
    let again = read_again(&saved);
    assert_eq!(again.left_out, [], "{what}");
    ours::assert_fits_the_model(&again.item);
    let back = ours::state(again.item);
    assert_alike(what, &board_form::board(state), &board_form::board(&back));
    saved
}

#[test]
fn t_kicad_05_a_board_reads_the_same_again() {
    let saved = assert_comes_back("a small board", &small());
    assert_eq!(summary(&saved), [("heights of components", 4)]);

    let saved = assert_comes_back("every item", &every_item());
    let expected = [
        ("heights of components", 2),
        ("pens that are too thin or too wide for their letters", 1),
        ("hidden texts on the board", 1),
        ("accepted problems", 2),
    ];
    assert_eq!(summary(&saved), expected);
    assert_comes_back("areas and rules", &own_rules());
    assert_comes_back("32 layers", &every_layer_used());
}

#[test]
fn t_kicad_05_rules_that_kicad_lacks_are_listed() {
    let sample = small_circuit();
    let mut board = sample.board();
    let current = |ampere: f64| Some(Quantity::try_from(ampere).unwrap());
    let named = |name: &str, class| NamedClass { name: name.into(), class, nets: Vec::new() };
    board.rules.default.current = current(0.5);
    board.rules.classes = vec![
        named("USB", NetClass { needs_ground: true, ..NetClass::default() }),
        named("Motor", NetClass { current: current(12.0), ..NetClass::default() }),
    ];
    board.rules.warmer_by = 20;
    let saved = write_project("x", None, Some(&settled(&sample, board)), &[]).unwrap();
    let expected = [
        ("currents of net classes", 2),
        ("that net classes need unbroken ground", 1),
        ("how much warmer copper may get", 1),
    ];
    assert_eq!(losses(&saved), expected);
}

#[test]
#[ignore = "slow"]
fn t_kicad_05_footprints_read_the_same_at_every_angle_and_on_both_sides() {
    for copper_layers in [2, 6] {
        let saved = assert_comes_back("a turned footprint", &turned(copper_layers));
        let footprints = saved.files.iter().filter(|file| file.path.ends_with(".kicad_mod")).count();
        assert_eq!((footprints, read_again(&saved).item.footprints.len()), (1, 1));
    }
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_kicad_05_demo_boards_read_the_same_again() {
    let demos = Demos::copied();
    for path in demos.named(&["ecc83-pp", "pic_programmer", "interf_u"]) {
        let state = ours::settled(ours::read(&path).item);
        assert_comes_back(&state.board.name, &state);
    }
}

#[test]
fn t_kicad_05_the_same_documents_become_the_same_files() {
    let state = turned(2);
    let write = || write_project("Some / board", None, Some(&state), &[]).unwrap();
    let saved = write();
    assert_eq!(saved, write());
    assert_eq!(name(&saved), "Some_board");
    let paths: Vec<_> = saved.files.iter().map(|file| file.path.as_str()).collect();
    let expected = [
        "Some_board.kicad_pro",
        "Some_board.kicad_pcb",
        "fp-lib-table",
        "Some_board.pretty/Every (thing), 1-2 'ä' {x}.kicad_mod",
    ];
    assert_eq!(paths, expected);
    assert!(file(&saved, "fp-lib-table").unwrap().contains("\"${KIPRJMOD}/Some_board.pretty\""));
}

#[test]
fn t_kicad_05_what_cannot_be_saved_says_why() {
    assert_eq!(write_project("x", None, None, &[]), Err(SaveError::Empty));
    let early = BoardState { is_settled: false, ..(*small()).clone() };
    assert_eq!(write_project("x", None, Some(&early), &[]), Err(SaveError::NotSettled));
    let sample = small_circuit();
    let mut board = sample.board();
    board.tracks = track("GND", CopperLayer::FRONT, &[Point::ORIGIN, Point::um(5_000_000, 0)]);
    assert_eq!(write_project("x", None, Some(&settled(&sample, board)), &[]), Err(SaveError::TooFar));
}
