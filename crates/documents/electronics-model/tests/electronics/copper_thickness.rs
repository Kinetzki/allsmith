//! How thick the copper of a board is, in edits and in files.

use allsmith_doc_checks::DocError;
use allsmith_electronics_model::{
    files,
    limits::MAX_COPPER_THICKNESS,
    testing::{Sample, every_board_item, every_circuit_item},
    *,
};

const fn nm(outer: i64, inner: i64) -> CopperThickness {
    CopperThickness { outer: Length::from_nm(outer), inner: Length::from_nm(inner) }
}

fn set(board: &Board, thickness: Length, copper_thickness: CopperThickness) -> Result<Board, DocError> {
    let sample = Sample::new();
    let edit = BoardEdit::SetLayers { copper_layers: board.copper_layers, thickness, copper_thickness };
    apply::edited_board(board, None, sample.catalog(), &[edit])
}

fn refusal(result: Result<Board, DocError>) -> (String, String) {
    match result.unwrap_err() {
        DocError::InvalidArgs { field, reason } => (field, reason),
        other => panic!("{other}"),
    }
}

#[test]
fn t_elec_30_a_board_keeps_how_thick_its_copper_is_and_all_else_stays() {
    let board = every_board_item(&every_circuit_item());
    assert_eq!(board.copper_thickness, CopperThickness::USUAL);
    let copper_thickness = nm(70_000, 35_000);
    let thicker = set(&board, board.thickness, copper_thickness).unwrap();
    assert_eq!(thicker, Board { copper_thickness, ..board });

    let on = |layer: &str| thicker.copper_thickness.on(layer.parse().unwrap()).nm();
    assert_eq!(["F.Cu", "In1.Cu", "In30.Cu", "B.Cu"].map(on), [70_000, 35_000, 35_000, 70_000]);
}

#[test]
fn t_elec_30_copper_is_thicker_than_nothing_and_at_most_a_millimetre() {
    let most = MAX_COPPER_THICKNESS.nm();
    let board = Board::new(BoardId::new(), "Main", None);
    let thick = Length::from_um(3_000);
    for possible in [1, 1_000, most] {
        assert!(set(&board, thick, nm(possible, possible)).is_ok(), "{possible}");
    }
    for wrong in [0, -1, most + 1, 35_000_000] {
        let reason = "must be above 0 and at most 1 mm".to_owned();
        let expected = |field: &str| (format!("edits[0].copper_thickness.{field}"), reason.clone());
        assert_eq!(refusal(set(&board, thick, nm(wrong, 17_500))), expected("outer"));
        assert_eq!(refusal(set(&board, thick, nm(35_000, wrong))), expected("inner"), "even without inner layers");
        let read =
            files::read::<Board>("b.json", &files::write(&Board { copper_thickness: nm(wrong, 1), ..board.clone() }));
        assert!(read.unwrap_err().to_string().contains("copper_thickness.outer"));
    }
}

#[test]
fn t_elec_30_all_copper_together_is_thinner_than_the_board() {
    let mut board = Board { copper_layers: 4, ..Board::new(BoardId::new(), "Main", None) };
    let copper = nm(70_000, 35_000);
    assert!(set(&board, Length::from_nm(210_001), copper).is_ok());
    let reason = "the board has to be thicker than the 0.21 mm of all its copper together".to_owned();
    let expected = ("edits[0].thickness".to_owned(), reason);
    assert_eq!(refusal(set(&board, Length::from_nm(210_000), copper)), expected);

    // A file may hold such a board. It opens, so that somebody can correct it.
    (board.thickness, board.copper_thickness) = (Length::from_um(100), copper);
    assert_eq!(files::read::<Board>("b.json", &files::write(&board)).unwrap(), board);
}

#[test]
fn t_doc_26_only_copper_that_is_not_the_usual_stands_in_the_file_of_a_board() {
    let board = Board::new(BoardId::new(), "Main", None);
    let usual = files::write(&board);
    assert!(!usual.contains("copper_thickness"), "{usual}");
    assert_eq!(files::read::<Board>("b.json", &usual).unwrap().copper_thickness, CopperThickness::USUAL);

    for (copper_thickness, [outer, inner]) in
        [(nm(70_000, 17_500), ["0.07", "0.0175"]), (nm(35_000, 35_000), ["0.035", "0.035"])]
    {
        let board = Board { copper_thickness, ..board.clone() };
        let text = files::write(&board);
        let expected = format!("  \"copper_thickness\": {{\n    \"outer\": {outer},\n    \"inner\": {inner}\n  }},\n");
        assert!(text.contains(&expected), "{text}");
        assert_eq!(files::read::<Board>("b.json", &text).unwrap(), board);
        let half = files::read::<Board>("b.json", &text.replacen("\"outer\"", "\"other\"", 1));
        assert!(half.unwrap_err().to_string().contains("unknown field `other`"));
    }
}
