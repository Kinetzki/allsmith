//! T-KICAD-02: ends of wires that KiCad holds with something that no page of ours has.

use std::sync::Arc;

use allsmith_doc_model::Project;
use allsmith_electronics_builder::{ElectronicsState, SolveSketch, update};
use allsmith_electronics_model::{Circuit, PinUse};

use super::{
    drawn::labels,
    support::{PROJECT, Sheet, files, read, sheet, summary},
};

/// Of parts that have none.
const NO_SKETCHES: SolveSketch<'static> = &|_, _| Err("there is none".to_owned());

struct Found {
    circuit: Circuit,
    left_out: Vec<(String, u32)>,
    /// What our check says about it.
    problems: Vec<&'static str>,
}

fn found(sheets: impl IntoIterator<Item = Sheet>) -> Found {
    let reading = read(&files(sheets)).unwrap();
    let circuit = reading.item.circuit.unwrap();
    let mut project = Project::new("Small");
    project.symbols = reading.item.symbols.into_iter().map(Arc::new).collect();
    project.circuits = vec![Arc::new(circuit.clone())];
    let state = update(&project, &ElectronicsState::default(), NO_SKETCHES);
    let problems = state.circuits[&circuit.id].problems.iter().map(|problem| problem.rule.key()).collect();
    let left_out = summary(&reading.left_out).into_iter().map(|(what, count, _)| (what.to_owned(), count)).collect();
    Found { circuit, left_out, problems }
}

fn pin<'c>(circuit: &'c Circuit, reference: &str, number: &str) -> Option<&'c PinUse> {
    circuit.components.iter().find(|item| item.reference == reference).unwrap().pins.get(number)
}

/// A resistor whose first pin is left open.
fn resistor(sheet: Sheet, reference: &str, row: i32) -> Sheet {
    sheet.part("R", reference, (20, row)).unused((18, row))
}

#[test]
fn t_kicad_02_a_wire_to_a_bus_ends_at_the_name_of_its_net() {
    let first = resistor(sheet(PROJECT), "R1", 20).wire((22, 20), (30, 20)).label("D0", (24, 20)).entry((30, 20));
    let second = first.part("R", "R2", (50, 30)).unused((52, 30)).wire((34, 30), (48, 30)).label("D0", (40, 30));
    let bus = second.entry((32, 28)).bus((32, 22), (32, 28)).label("D[0..1]", (32, 25));
    let found = found([bus]);
    let expected = ["D0 24,20 None", "D0 30,20 None", "D0 34,30 Half", "D0 40,30 None"];
    assert_eq!(labels(&found.circuit.pages[0]), expected);
    assert_eq!(found.problems, [""; 0]);
    assert_eq!(found.left_out, [("buses, whose nets are kept by name".to_owned(), 1)]);
}

#[test]
fn t_kicad_02_a_net_that_leaves_a_sheet_for_nowhere_has_no_name_outside() {
    let outside = || sheet(PROJECT).within("S", "sub", (40, 10), &[("RUN", 2)]).unused((40, 12));
    let inside = || resistor(sheet("sub"), "R1", 20).wire((22, 20), (26, 20)).upwards("RUN", (26, 20));

    let one = found([outside(), inside()]);
    assert_eq!((labels(&one.circuit.pages[0]), labels(&one.circuit.pages[1]).len()), (vec![], 1));
    assert_eq!(pin(&one.circuit, "R1", "2"), Some(&PinUse::Unused));
    assert_eq!((one.problems, one.left_out), (vec![], vec![]));

    let two = found([outside(), inside().part("R", "R2", (28, 20)).unused((30, 20))]);
    assert_eq!(labels(&two.circuit.pages[0]), [""; 0]);
    assert_ne!(pin(&two.circuit, "R1", "2"), Some(&PinUse::Unused));
    assert_eq!((two.problems, two.left_out), (vec![], vec![]));

    let wired = outside().part("R", "R3", (34, 12)).unused((32, 12)).wire((36, 12), (40, 12));
    let wired = found([wired, inside()]);
    let name_at = |reference: &str| match pin(&wired.circuit, reference, "2") {
        Some(PinUse::Net { net, .. }) => net.to_string(),
        other => panic!("{reference} has {other:?}"),
    };
    assert_eq!(name_at("R1"), name_at("R3"));
    assert_eq!(wired.left_out, [("marks for unused pins that belong to no single pin".to_owned(), 1)]);
}

#[test]
fn t_kicad_02_a_wire_to_a_mark_goes_or_ends_at_the_name_of_its_net() {
    let marked = || resistor(sheet(PROJECT), "R1", 20).wire((22, 20), (30, 20)).unused((30, 20));
    let alone = found([marked()]);
    assert_eq!((alone.circuit.pages[0].wires.len(), labels(&alone.circuit.pages[0])), (0, vec![]));
    assert_eq!(pin(&alone.circuit, "R1", "2"), Some(&PinUse::Unused));
    assert_eq!((alone.problems, alone.left_out), (vec![], vec![]));

    let named = found([marked().label("A", (25, 20))]);
    assert_eq!(named.circuit.pages[0].wires.len(), 1);
    assert_eq!(labels(&named.circuit.pages[0]), ["A 25,20 None", "A 30,20 None"]);
    assert_eq!(pin(&named.circuit, "R1", "2"), Some(&PinUse::Unused));
    assert_eq!((named.problems, named.left_out), (vec![], vec![]));

    let two = resistor(sheet(PROJECT), "R1", 20).wire((22, 20), (25, 20)).part("R", "R2", (27, 20)).unused((29, 20));
    let two = found([two.wire((25, 20), (25, 30)).unused((25, 30))]);
    assert_eq!(labels(&two.circuit.pages[0]), ["Net-(R1-Pad2) 25,30 ThreeQuarters"]);
    assert_eq!(two.problems, [""; 0]);
    assert_eq!(two.left_out, [("marks for unused pins that belong to no single pin".to_owned(), 1)]);
}
