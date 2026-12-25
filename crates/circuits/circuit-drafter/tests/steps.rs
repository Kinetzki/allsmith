mod common;

use allsmith_circuit_drafter::{CircuitStep, DraftError, MAX_STEPS, NewComponent};
use allsmith_doc_model::{CircuitId, DocError};
use allsmith_electronics_model::{testing::Sample, *};

use common::*;

const CONTROL: &str = "must not contain control characters";

#[test]
fn a_refusal_names_the_place_in_the_steps() {
    let bench = Bench::new(Sample::new().with("R", &["R1"]));
    let resistor = || part("Device:R");
    let named = |reference: &str| NewComponent { reference: Some(reference.into()), ..resistor() };
    let worth = |value: String| NewComponent { value: Some(value), ..resistor() };
    let elsewhere = |at| NewComponent { page: Some(PageId::new()), at, ..resistor() };
    let far_away = || NewComponent { at: Some(Point::um(3_000_000, 0)), ..resistor() };
    let no_page = "is not a page of this circuit";
    let supply = "is a supply symbol, which stands on a page without being a component";
    let cases = [
        (vec![], "edits", "must not be empty"),
        (vec![add([])], "edits[0].components", "must not be empty"),
        (vec![resistors(1), connect("SDA", &[])], "edits[1].pins", "must not be empty"),
        (vec![disconnect(&[])], "edits[0].pins", "must not be empty"),
        (vec![resistors(1), add([resistor(), named("R\n2")])], "edits[1].components[1].reference", CONTROL),
        (vec![add([worth("k".repeat(1001))])], "edits[0].components[0].value", "must be at most 1000 characters"),
        (vec![add([elsewhere(None)])], "edits[0].components[0].page", no_page),
        (vec![add([elsewhere(Some(Point::ORIGIN))])], "edits[0].components[0].page", no_page),
        (vec![add([far_away()])], "edits[0].components[0].at", "must be within 2000 mm of the origin"),
        (vec![add([part("Device:GND")])], "edits[0].components[0].symbol", supply),
        (vec![connect(" ", &["R1.1"])], "edits[0].net", "must not be empty"),
        (vec![connect("SDA", &["R1.1"]), connect("A\tB", &["R1.1"])], "edits[1].net", CONTROL),
        (vec![connect("SDA", &["R1.1", "R1"])], "edits[0].pins[1]", "must be a reference and a pin, such as U1.3"),
    ];
    for (steps, field, reason) in cases {
        assert_eq!(bench.draft(&steps), Err(refused(field, reason)));
    }
}

#[test]
fn a_reference_can_be_used_only_once() {
    let bench = Bench::new(Sample::new().with("R", &["R1"]));
    let named = |reference: &str| add([NewComponent { reference: Some(reference.into()), ..part("Device:R") }]);
    for (steps, reference) in [(vec![named("r1")], "r1"), (vec![named("R5"), named("R5")], "R5")] {
        let expected = DocError::ReferenceTaken { reference: reference.into() };
        assert_eq!(bench.draft(&steps), Err(DraftError::Refused(expected)));
    }
}

#[test]
fn the_number_of_steps_and_components_is_limited() {
    let bench = Bench::new(Sample::new().with("R", &["R1"]));
    let free = |count: usize| -> Vec<CircuitStep> { std::iter::repeat_n(disconnect(&["R1.1"]), count).collect() };
    assert_eq!(bench.draft(&free(MAX_STEPS)), Ok(vec![]));
    let too_many = |what, limit| Err(DraftError::Refused(DocError::LimitReached { what, limit }));
    assert_eq!(bench.draft(&free(MAX_STEPS + 1)), too_many("edits in one change", MAX_STEPS));

    let mut bench = Bench::empty();
    let small = Size::square(Length::from_um(20_000));
    bench.page().size = small;
    assert_eq!(bench.draft(&[resistors(201)]), too_many("pages", 200));
}

#[test]
fn a_circuit_that_does_not_exist_is_not_found() {
    let bench = Bench::empty();
    let id = CircuitId::new();
    let drafted = allsmith_circuit_drafter::draft(&bench.project, id, &bench.nets(), &[resistors(1)], &bench.library);
    let expected = DocError::NotFound { what: "circuit", id: id.to_string() };
    assert_eq!(drafted, Err(DraftError::Refused(expected)));
}

#[test]
fn the_same_steps_give_the_same_circuit() {
    let steps = [
        add((0..40).map(|index| part(["Device:R", "Device:C", "Device:MCU"][index % 3]))),
        connect("SDA", &["U1.3", "U2.3", "R3.1"]),
    ];
    let shown = || {
        let mut bench = Bench::empty();
        bench.change(&steps);
        let components = bench.circuit().components.iter();
        let shown = components.map(|component| {
            (component.reference.clone(), component.units[0].at, component.pins.keys().cloned().collect::<Vec<_>>())
        });
        shown.collect::<Vec<_>>()
    };
    assert_eq!(shown(), shown());
}

#[test]
fn steps_that_change_nothing_give_no_commands() {
    let bench = Bench::new(Sample::new().with("R", &["R1"]));
    let steps = [connect("SDA", &["R1.1"]), disconnect(&["R1.1"])];
    assert_eq!(bench.draft(&steps), Ok(vec![]), "the second takes back what the first did");
}
