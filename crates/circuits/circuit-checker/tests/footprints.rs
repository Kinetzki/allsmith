//! T-ERC-05: components that do not fit their footprints.

mod common;

use std::sync::Arc;

use allsmith_electronics_model::{PinKind::*, testing::Sample, *};
use allsmith_electronics_state::{CircuitProblem, CircuitRule, PageItem, Severity};

use common::*;

fn found(sample: &Sample) -> Vec<CircuitProblem> {
    let problems = allsmith_circuit_checker::check(&with_board(sample)).into_iter();
    problems.filter(|problem| [CircuitRule::PinWithoutPad, CircuitRule::NoFootprint].contains(&problem.rule)).collect()
}

fn found_texts(sample: &Sample) -> Vec<String> {
    let problems = found(sample).into_iter();
    problems.map(|problem| (problem.severity == Severity::Error).then_some(problem.text).expect("an error")).collect()
}

#[test]
fn t_erc_05_a_component_that_does_not_fit_its_footprint_is_an_error() {
    let mut sample = Sample::new().with("MCU", &["U1"]).with("R", &["R1", "R2"]);
    component(&mut sample, "R2").footprint = None;
    let expected = ["the footprint R_0603 of U1 has no pad for the pins 3, 4 and 5", "R2 has no footprint"];
    assert_eq!(found_texts(&sample), expected);
    let problems = found(&sample);
    let (u1, r2) = (sample.id_of("U1"), sample.id_of("R2"));
    let pins = ["3", "4", "5"].map(|number| PageItem::Pin { component: u1, number: number.into() });
    assert_eq!(problems[0].items, pins);
    assert_eq!(problems[1].items, [PageItem::Unit { component: r2, unit: 1 }]);
    let page = Some(sample.circuit.pages[0].id);
    let places: Vec<_> = problems.iter().map(|problem| (problem.page, problem.at)).collect();
    assert_eq!(places, [(page, Point::um(25_400, 101_600)), (page, Point::um(76_200, 101_600))]);

    let rules = [CircuitRule::PinWithoutPad, CircuitRule::NoFootprint];
    assert_eq!(texts(&sample, &rules), [""; 0], "nothing without a board");
}

#[test]
fn t_erc_05_components_that_do_not_belong_on_the_board_need_no_footprint() {
    let mut sample = Sample::new().with("MCU", &["U1"]).with("R", &["R1"]);
    component(&mut sample, "U1").presence.on_board = false;
    let resistor = component(&mut sample, "R1");
    (resistor.presence.on_board, resistor.footprint) = (false, None);
    assert_eq!(found_texts(&sample), [""; 0]);
    component(&mut sample, "R1").presence.on_board = true;
    component(&mut sample, "R1").fitted = false;
    assert_eq!(found_texts(&sample), ["R1 has no footprint"], "one that is not fitted has its pads on the board");
}

#[test]
fn t_erc_05_numbers_are_compared_as_text_and_named_once() {
    let mut sample = Sample::new();
    let pins: &[PinOf] = &[("A10", "", Passive), ("01", "", Passive), ("2", "", Passive), ("9", "", Passive)];
    add_part(&mut sample, "BGA", &[pins, pins]);
    let mut sample = sample.with("BGA", &["U1"]);
    assert_eq!(found_texts(&sample), ["the footprint R_0603 of U1 has no pad for the pins 9, 01 and A10"]);

    let pads = Arc::make_mut(&mut sample.footprints[0]);
    pads.pads[0].number = "01".into();
    pads.pads.push(Pad { number: "A10".into(), ..pads.pads[0].clone() });
    pads.pads.push(Pad { number: String::new(), ..pads.pads[0].clone() });
    assert_eq!(found_texts(&sample), ["the footprint R_0603 of U1 has no pad for pin 9"]);
}

#[test]
fn t_erc_05_many_numbers_are_counted() {
    let numbers: Vec<String> = (1..=220).map(|number| number.to_string()).collect();
    let pins: Vec<PinOf> = numbers.iter().map(|number| (number.as_str(), "", Passive)).collect();
    let mut sample = Sample::new();
    add_part(&mut sample, "TWELVE", &[&pins[..12]]);
    add_part(&mut sample, "THIRTEEN", &[&pins[..13]]);
    add_part(&mut sample, "HUGE", &[&pins]);
    let sample = sample.with("TWELVE", &["U1"]).with("THIRTEEN", &["U2"]).with("HUGE", &["U3"]);
    let start = "the footprint R_0603 of";
    let expected = [
        format!("{start} U1 has no pad for the pins 3, 4, 5, 6, 7, 8, 9, 10, 11 and 12"),
        format!("{start} U2 has no pad for the pins 3, 4, 5, 6, 7, 8, 9, 10, 11, 12 and 1 more"),
        format!("{start} U3 has no pad for the pins 3, 4, 5, 6, 7, 8, 9, 10, 11, 12 and 208 more"),
    ];
    assert_eq!(found_texts(&sample), expected);
    let counts: Vec<_> = found(&sample).iter().map(|problem| problem.items.len()).collect();
    assert_eq!(counts, [10, 11, limits::MAX_PROBLEM_ITEMS]);
}

#[test]
fn t_erc_05_a_pin_that_must_stay_open_needs_no_pad() {
    let mut sample = Sample::new();
    let pins: &[PinOf] = &[("1", "", Passive), ("2", "", Passive), ("3", "NC", NotConnected), ("4", "", Free)];
    add_part(&mut sample, "SOT", &[pins]);
    let sample = sample.with("SOT", &["U1"]);
    assert_eq!(found_texts(&sample), ["the footprint R_0603 of U1 has no pad for pin 4"]);
}

/// The builder lists those as links that lead nowhere.
#[test]
fn t_erc_05_what_the_project_lacks_is_left_to_others() {
    let mut sample = Sample::new().with("MCU", &["U1"]).with("R", &["R1"]);
    component(&mut sample, "R1").footprint = Some(FootprintId::new());
    sample.symbols.retain(|symbol| symbol.name != "MCU");
    component(&mut sample, "U1").footprint = None;
    assert_eq!(found_texts(&sample), [""; 0]);
}
