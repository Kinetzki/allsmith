//! T-KICAD-27: how thick the layers of a board are that we write.

use std::sync::Arc;

use allsmith_electronics_model::CopperThickness;
use allsmith_electronics_state::BoardState;
use allsmith_kicad_format::write_project;

use super::{
    everything::length,
    in_kicad::saved,
    samples::small_circuit,
    support::{file, settled},
};
use crate::boards::{
    measured::{self, MeasuredBoard},
    python::ask,
    stackup::OF_KICAD,
};

/// Half of the last digit that KiCad names, in nanometres.
const ROUNDING: i64 = 50;

/// `copper` is that of an outer and of an inner layer.
fn board(copper_layers: u8, thickness: f64, copper: [f64; 2]) -> Arc<BoardState> {
    let sample = small_circuit();
    let mut board = sample.board();
    board.name = "Board".into();
    board.copper_layers = copper_layers;
    board.thickness = length(thickness);
    let [outer, inner] = copper.map(length);
    board.copper_thickness = CopperThickness { outer, inner };
    settled(&sample, board)
}

#[test]
fn t_kicad_27_with_kicads_copper_a_board_gets_the_layers_that_kicad_assumes() {
    let saved = write_project("Board", None, Some(&board(4, 1.6, [0.035, 0.035])), &[]).unwrap();
    let without_spaces = |text: &str| text.split_whitespace().collect::<String>();
    let written = without_spaces(file(&saved, "Board.kicad_pcb").unwrap());
    assert!(written.contains(&format!("(setup{}(", without_spaces(OF_KICAD))), "{written}");
}

#[test]
fn t_kicad_27_in_a_board_thinner_than_its_copper_nothing_is_left_for_insulation() {
    let saved = write_project("Board", None, Some(&board(4, 0.2, [0.07, 0.035])), &[]).unwrap();
    let written = file(&saved, "Board.kicad_pcb").unwrap();
    assert_eq!(written.matches("(thickness 0)").count(), 3, "{written}");
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_kicad_27_kicad_finds_our_copper_and_layers_that_add_up_to_the_board() {
    let usual = [0.035, 0.0175];
    // Copper layers, the thickness of the board, its copper, and all layers together.
    let cases = [
        (2, 1.6, usual, 1.6),
        (4, 1.6, usual, 1.6),
        (6, 0.8, usual, 0.8),
        (2, 1.6, [0.07, 0.0175], 1.6),
        (4, 1.0, [0.07, 0.035], 1.0),
        (6, 2.4, [0.105, 0.07], 2.4),
        (4, 0.6, [0.012, 0.0152], 0.6),
        (2, 0.1, usual, 0.1),
        (4, 0.25, [0.07, 0.035], 0.25),
        // Thicker than its copper, but not by as much as two layers of solder mask.
        (4, 0.215, [0.07, 0.035], 0.23),
    ];
    let boards: Vec<_> =
        cases.iter().map(|&(layers, thickness, copper, _)| ("", board(layers, thickness, copper))).collect();
    let folder = tempfile::tempdir().unwrap();
    let (kicad, remarks): (Vec<MeasuredBoard>, _) = ask(measured::SCRIPT, &saved(folder.path(), &boards));
    assert_eq!(remarks, "");
    assert_eq!(kicad.len(), cases.len());
    for (case, kicad) in cases.iter().zip(kicad) {
        let (layers, thickness, [outer, inner], total) = *case;
        let stackup = kicad.stackup.expect("the board says how thick its layers are");
        let mut copper = vec![length(inner).nm(); layers.into()];
        copper[0] = length(outer).nm();
        *copper.last_mut().unwrap() = length(outer).nm();
        assert_eq!((kicad.thickness, &stackup.copper), (length(thickness).nm(), &copper), "{case:?}");
        let rounding = ROUNDING * (2 * i64::from(layers) + 1);
        assert!((stackup.total - length(total).nm()).abs() <= rounding, "{case:?}: {}", stackup.total);
    }
}
