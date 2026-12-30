//! How much current the nets of a class carry, and how much warmer copper may get from it.

use allsmith_doc_checks::DocError;
use allsmith_electronics_model::{
    files,
    testing::{Sample, every_board_item, every_circuit_item},
    *,
};

fn ampere(current: f64) -> Option<Quantity> {
    Some(Quantity::try_from(current).unwrap())
}

fn set(board: &Board, change: impl Fn(&mut Rules)) -> Result<Board, DocError> {
    let mut rules = board.rules.clone();
    change(&mut rules);
    apply::edited_board(board, None, Sample::new().catalog(), &[BoardEdit::SetRules { rules }])
}

fn board() -> Board {
    let mut board = every_board_item(&every_circuit_item());
    board.rules.classes =
        vec![NamedClass { name: "Supply".into(), class: NetClass::default(), nets: vec!["VCC".into()] }];
    board
}

#[test]
fn t_elec_51_a_board_keeps_currents_and_how_much_warmer_copper_may_get() {
    let before = board();
    let changed = set(&before, |rules| {
        rules.warmer_by = 20;
        rules.default.current = ampere(0.5);
        rules.classes[0].class.current = ampere(12.5);
        rules.classes[0].class.needs_ground = true;
    });
    let changed = changed.unwrap();
    let text = files::write(&changed);
    for line in ["\"current\": 0.5", "\"current\": 12.5", "\"needs_ground\": true", "\"warmer_by\": 20"] {
        assert_eq!(text.matches(line).count(), 1, "{line} in {text}");
    }
    assert_eq!(files::read::<Board>("b.json", &text).unwrap(), changed);
    assert_eq!(changed.rules.class_of(Some(&"VCC".into())).current, ampere(12.5));

    let without = set(&changed, |rules| *rules = before.rules.clone()).unwrap();
    assert_eq!(without, before);
}

#[test]
fn t_elec_51_the_file_of_a_board_without_them_is_as_before() {
    let text = files::write(&board());
    for field in ["current", "needs_ground", "warmer_by"] {
        assert!(!text.contains(field), "{field} in {text}");
    }
    let rules = files::read::<Board>("b.json", &text).unwrap().rules;
    assert_eq!((rules.warmer_by, rules.default.current, rules.default.needs_ground), (10, None, false));
}

#[test]
fn t_elec_51_a_value_out_of_range_is_refused_with_its_field() {
    let refusal = |change: &dyn Fn(&mut Rules)| match set(&board(), change) {
        Ok(_) => None,
        Err(DocError::InvalidArgs { field, reason }) => Some((field, reason)),
        Err(other) => panic!("{other}"),
    };
    let refused = |field: &str, reason: &str| Some((format!("edits[0].rules.{field}"), reason.to_owned()));
    for possible in [0.001, 100.0] {
        assert_eq!(refusal(&|rules| rules.default.current = ampere(possible)), None);
    }
    for wrong in [0.0, -1.0, 100.1, 101.0] {
        let reason = "must be above 0 and at most 100 A";
        assert_eq!(refusal(&|rules| rules.default.current = ampere(wrong)), refused("default.current", reason));
        let of_class = refusal(&|rules| rules.classes[0].class.current = ampere(wrong));
        assert_eq!(of_class, refused("classes[0].class.current", reason));
    }
    for possible in [10, 100] {
        assert_eq!(refusal(&|rules| rules.warmer_by = possible), None);
    }
    for wrong in [0, 9, 101] {
        assert_eq!(refusal(&|rules| rules.warmer_by = wrong), refused("warmer_by", "must be from 10 to 100 K"));
    }
}
