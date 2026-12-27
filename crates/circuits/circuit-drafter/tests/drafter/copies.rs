use allsmith_circuit_drafter::{DraftError, NewComponent};
use allsmith_doc_model::Command;
use allsmith_electronics_model::{
    testing::{Sample, simulating::model_from_file},
    *,
};

use crate::common::*;

const R_0603: &str = "Samples:R_0603";

fn with_footprint(symbol: &str, footprint: &str) -> NewComponent {
    NewComponent { footprint: Some(footprint.parse().unwrap()), ..part(symbol) }
}

/// Names of the symbols, footprints and models that the commands add, then how many edits there are.
fn added(commands: &[Command]) -> (Vec<&str>, usize) {
    let mut names = Vec::new();
    for command in commands {
        match command {
            Command::AddSymbol { symbol } => names.push(symbol.name.as_str()),
            Command::AddFootprint { footprint } => names.push(footprint.name.as_str()),
            Command::AddSimulationModel { simulation_model } => names.push(simulation_model.name.as_str()),
            Command::EditCircuit { edits, .. } => return (names, edits.len()),
            other => panic!("{other:?} does not belong here"),
        }
    }
    (names, 0)
}

#[test]
fn library_parts_are_copied_once_and_asked_for_once() {
    let mut bench = Bench::empty();
    let step = add([with_footprint("Device:R", R_0603), part("Device:C"), with_footprint("Device:R", R_0603)]);
    let commands = bench.change(&[step.clone(), step]);
    assert_eq!(added(&commands), (vec!["R", "C", "R_0603"], 6));
    assert_eq!(*bench.library.asked.borrow(), ["Device:R", R_0603, "Device:C"]);
    let [resistor, _] = &bench.project.symbols[..] else { panic!("two symbols") };
    assert_eq!(resistor.source, Some(LibraryRef::new("Device", "R")));
    assert_ne!(resistor.id, bench.library.symbols[0].id, "a copy is something of its own");
    assert_eq!(bench.component("R1").symbol, bench.component("R4").symbol);
    assert_eq!(bench.component("R1").footprint, Some(bench.project.footprints[0].id));

    let commands = bench.change(&[add([with_footprint("Device:R", R_0603)])]);
    assert_eq!(added(&commands), (vec![], 1), "what the project has is used again");
}

#[test]
fn another_content_under_the_same_name_becomes_a_second_copy() {
    let mut bench = Bench::new(Sample::new());
    let known = bench.project.symbols.clone();
    bench.library.symbols[0].description = "A newer resistor".into();
    bench.library.footprints[0].description = "A newer footprint".into();
    let commands = bench.change(&[add([with_footprint("Device:R", R_0603)])]);
    assert_eq!(added(&commands), (vec!["R_2", "R_0603_2"], 1));
    assert_eq!(bench.project.symbols[..known.len()], known[..], "the old one stays as it is");
    let used = bench.project.catalog().symbol(bench.component("R1").symbol).unwrap();
    assert_eq!((used.name.as_str(), used.description.as_str()), ("R_2", "A newer resistor"));

    bench.library.symbols[0].source = Some(LibraryRef::new("Other", "R"));
    let commands = bench.change(&[add([part("Other:R")])]);
    assert_eq!(added(&commands), (vec!["R_3"], 1), "the same content from somewhere else is not the same part");
}

#[test]
fn t_session_44_a_new_component_gets_the_model_of_its_symbol_and_the_others_stay_as_they_are() {
    let mut bench = Bench::empty();
    bench.change(&[add([part("Device:R")])]);
    let model = model_from_file("Real resistor", &["1", "2"], &["R1 1 2 1k"]);
    let copies = vec![ModelCopy::from(["1", "2"].map(|pin| (pin.into(), pin.into())))];
    bench.library.simulations.push(("Device:R".parse().unwrap(), model.clone(), copies.clone()));

    let commands = bench.change(&[add([part("Device:R"), part("Device:C"), part("Device:R")])]);
    assert_eq!(added(&commands), (vec!["C", "Real resistor"], 3));
    let [used] = &bench.project.simulation_models[..] else { panic!("one model") };
    assert_eq!((&used.name, &used.behavior), (&model.name, &model.behavior));
    assert_ne!(used.id, model.id, "a copy is something of its own");
    let given = Some(ComponentSimulation::Model { model: used.id, copies });
    let simulations = ["R1", "R2", "C1", "R3"].map(|reference| bench.component(reference).simulation.clone());
    assert_eq!(simulations, [None, given.clone(), None, given.clone()]);

    let commands = bench.change(&[add([part("Device:R")])]);
    assert_eq!(added(&commands), (vec![], 1), "what the project has is used again");
    assert_eq!(bench.component("R4").simulation, given);
}

#[test]
fn a_new_component_starts_with_what_its_symbol_and_footprint_say() {
    let mut bench = Bench::empty();
    let nowhere = Presence { on_board: true, in_bill: true, in_placement: false };
    (bench.library.symbols[0].value, bench.library.symbols[0].presence) = ("10k".into(), nowhere);
    bench.library.footprints[0].presence = Presence { in_bill: false, ..Presence::default() };
    let given =
        NewComponent { reference: Some("R7".into()), value: Some("4k7".into()), ..with_footprint("Device:R", R_0603) };
    bench.change(&[add([part("Device:R"), given, part("Device:R")])]);
    let start = |reference: &str| {
        let component = bench.component(reference);
        (component.value.as_str(), component.presence, component.footprint.is_some(), component.fitted)
    };
    assert_eq!(start("R1"), ("10k", nowhere, false, true));
    assert_eq!(start("R7"), ("4k7", Presence { on_board: true, in_bill: false, in_placement: false }, true, true));
    assert_eq!(bench.circuit().components[2].reference, "R2", "the first number that is free");
}

#[test]
fn the_footprint_comes_from_the_step_or_else_from_the_symbol() {
    let mut bench = Bench::empty();
    bench.library.symbols[0].footprint = Some(R_0603.parse().unwrap());
    bench.library.symbols[1].footprint = Some("Samples:Missing".parse().unwrap());
    let parts = [
        part("Device:R"),
        with_footprint("Device:R", "Samples:Pins_1x02"),
        part("Device:C"),
        part("Device:C"),
        with_footprint("Device:C", R_0603),
    ];
    bench.change(&[add(parts)]);
    let footprint = |reference: &str| {
        let id = bench.component(reference).footprint?;
        Some(bench.project.catalog().footprint(id).unwrap().name.clone())
    };
    let names = ["R1", "R2", "C1", "C2", "C3"].map(footprint);
    assert_eq!(names, [Some("R_0603".into()), Some("Pins_1x02".into()), None, None, Some("R_0603".into())]);
    let asked = bench.library.asked.borrow().iter().filter(|name| *name == "Samples:Missing").count();
    assert_eq!(asked, 1);
}

#[test]
fn what_a_step_names_must_be_in_the_library() {
    let mut bench = Bench::empty();
    bench.library.symbols[0].footprint = Some("Samples:Missing".parse().unwrap());
    let cases = [
        (vec![part("Device:Nothing")], "no symbol Device:Nothing"),
        (vec![with_footprint("Device:R", "Samples:Nothing")], "no footprint Samples:Nothing"),
        (vec![part("Device:R"), with_footprint("Device:C", "Samples:Missing")], "no footprint Samples:Missing"),
    ];
    for (parts, expected) in cases {
        let refused = bench.draft(&[resistors(1), add(parts)]);
        assert_eq!(refused, Err(DraftError::Parts(expected.to_owned())));
        assert_eq!(refused.unwrap_err().to_string(), expected);
    }
}
