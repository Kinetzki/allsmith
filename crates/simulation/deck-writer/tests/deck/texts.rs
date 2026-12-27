use allsmith_deck_writer::{Deck, less_exact, write};
use allsmith_electronics_model::{Calculation, NetName, TestSetup};
use allsmith_simulation_state::Named;

use crate::{at_rest, parts, quantity, rc, state, supply, switched_on, with_values};

fn lines(deck: &Deck) -> Vec<&str> {
    deck.text.lines().collect()
}

#[test]
fn t_deck_01_the_rc_circuit_with_its_test_setup() {
    let deck = write(&state(&rc()), &switched_on()).unwrap();
    let expected = [
        "* allsmith",
        "r1 n2 n1 1e3",
        "c2 n1 0 1e-6",
        "v1 n2 0 dc 5e0",
        ".temp 2.7e1",
        ".save v(n1)",
        ".save v(n2)",
        ".options method=gear trtol=1",
        ".tran 5e-6 5e-3 0 5e-6 uic",
        ".end",
    ];
    assert_eq!(lines(&deck), expected);
    assert_eq!(deck.names.find("n1"), Some(Named::Net(&NetName::new("OUT"))));
    assert_eq!(deck.names.find("n2"), Some(Named::Net(&NetName::new("VIN"))));
    assert_eq!(deck.names.find("r1"), Some(Named::Component("R1")));
    assert_eq!(deck.names.find("c2"), Some(Named::Component("C1")));
    assert_eq!(deck.names.find("v1"), Some(Named::Source("supply")));
    for unknown in ["n0", "n3", "0", "", "Ω1", "v2", "n"] {
        assert_eq!(deck.names.find(unknown), None, "{unknown}");
    }

    let deck = write(&state(&rc()), &at_rest()).unwrap();
    assert_eq!(lines(&deck)[7..], [".op", ".end"]);

    let calculation = Calculation::OverFrequency {
        from: quantity(1.0),
        to: quantity(1e5),
        points_per_decade: 20,
        input: "supply".into(),
    };
    let deck = write(&state(&rc()), &TestSetup { calculation, ..at_rest() }).unwrap();
    assert_eq!(lines(&deck)[3], "v1 n2 0 dc 5e0 ac 1");
    assert_eq!(lines(&deck)[7..], [".ac dec 20 1e0 1e5", ".end"]);
}

#[test]
fn t_deck_21_over_time_a_calculation_can_be_written_less_exactly() {
    let deck = write(&state(&rc()), &switched_on()).unwrap();
    let coarser = [1e-12, 1e-11].map(|charge| {
        let settings = format!(".options method=gear trtol=1 chgtol={charge:e}");
        let lines = deck.text.lines().map(|line| if line.starts_with(".options") { &*settings } else { line });
        lines.map(|line| format!("{line}\n")).collect::<String>()
    });
    assert_eq!(less_exact(&deck.text).collect::<Vec<_>>(), coarser);
}

#[test]
fn t_deck_03_numbers_have_no_letters_for_the_size() {
    for (value, volts, expected) in [
        ("1M", 5.0, ["r1 n2 n1 1e6", "v1 n2 0 dc 5e0"]),
        ("1m", 1e-12, ["r1 n2 n1 1e-3", "v1 n2 0 dc 1e-12"]),
        ("0", -0.1, ["r1 n2 n1 1e-3", "v1 n2 0 dc -1e-1"]),
        ("4k7", 12.5, ["r1 n2 n1 4.7e3", "v1 n2 0 dc 1.25e1"]),
    ] {
        let sample = with_values(rc(), &[("R1", value)]);
        let setup = TestSetup { sources: vec![supply("VIN", volts)], ..at_rest() };
        let deck = write(&state(&sample), &setup).unwrap();
        assert_eq!([lines(&deck)[1], lines(&deck)[3]], expected);
    }
}

#[test]
fn a_part_that_no_current_can_flow_through_is_not_written() {
    let sample = parts().with("R", &["R1", "R2", "R3"]);
    let sample = sample.connect("VIN", &[("R1", "1"), ("R2", "1"), ("R2", "2"), ("R3", "1")]);
    let sample = with_values(sample.connect("GND", &[("R1", "2")]), &[("R1", "1k"), ("R2", "1k"), ("R3", "1k")]);
    let deck = write(&state(&sample), &at_rest()).unwrap();
    let expected = ["* allsmith", "r1 n1 0 1e3", "v1 n1 0 dc 5e0", ".temp 2.7e1", ".save v(n1)", ".op", ".end"];
    assert_eq!(lines(&deck), expected);
}

#[test]
fn t_deck_12_no_text_of_the_circuit_gets_to_the_simulator() {
    let sample = parts().with("R", &["R1 0 0 1"]);
    let bad = "x) .control";
    let sample = sample.connect(bad, &[("R1 0 0 1", "1")]).connect("GND", &[("R1 0 0 1", "2")]);
    let sample = with_values(sample, &[("R1 0 0 1", "1k")]);
    let mut setup = TestSetup { sources: vec![supply(bad, 5.0)], ..at_rest() };
    setup.sources[0].name = ".end".into();
    let deck = write(&state(&sample), &setup).unwrap();
    let expected = ["* allsmith", "r1 n1 0 1e3", "v1 n1 0 dc 5e0", ".temp 2.7e1", ".save v(n1)", ".op", ".end"];
    assert_eq!(lines(&deck), expected);
}
