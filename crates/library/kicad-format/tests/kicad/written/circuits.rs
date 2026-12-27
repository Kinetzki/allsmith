//! T-KICAD-05: circuits that are read again.

use std::{
    collections::BTreeSet,
    sync::Arc,
    time::{Duration, Instant},
};

use allsmith_electronics_model::{
    Component, PinUse, Point, SymbolId, check,
    testing::{Sample, every_board_item, every_circuit_item, large, two_pins},
};
use allsmith_electronics_state::CircuitState;
use allsmith_kicad_format::{SavedProject, Source, read_symbols, testing::kicad, write_project, write_symbol};

use super::{
    alike::assert_alike,
    board_form, circuit_form,
    circuit_samples::{
        between_steps, component, empty, hostile, several_pages, shared_pins, strange, strange_symbol, turned, wired,
    },
    support::{Documents, documents_of, file, losses, read_again, read_from},
};

/// Small ones, two of them with several pages.
const DEMOS: [&str; 4] = [
    "ecc83/ecc83-pp.kicad_pro",
    "complex_hierarchy/complex_hierarchy.kicad_pro",
    "simulation/subsheets/mainsheet.kicad_pro",
    "sonde xilinx/sonde xilinx.kicad_pro",
];

/// For the program that people get. Without its optimizations, the same work takes far longer.
const TIME: Duration = Duration::from_millis(if cfg!(debug_assertions) { 5_000 } else { 500 });

/// Saves the documents, reads them again and compares.
#[track_caller]
pub fn assert_comes_back(what: &str, documents: &Documents) -> SavedProject {
    let saved = documents.save();
    let again = read_again(&saved);
    assert_eq!(again.left_out, [], "{what}");
    assert_eq!((again.item.differences.as_slice(), again.item.wanted.len()), (&[][..], 0), "{what}");
    check::circuit(again.item.circuit.as_ref().expect("the project has a schematic")).unwrap();
    again.item.symbols.iter().for_each(|symbol| check::symbol(symbol).unwrap());
    let back = Documents::from(again.item);
    let form = |documents: &Documents| circuit_form::circuit(&documents.circuit(), &documents.footprints);
    assert_alike(what, &form(documents), &form(&back));
    if let Some(board) = documents.board() {
        let back = back.board().expect("the project has a board");
        assert_alike(what, &board_form::board(&board), &board_form::board(&back));
    }
    saved
}

#[test]
fn t_kicad_05_a_circuit_reads_the_same_again() {
    let small = Sample::new().with("R", &["R1", "R2"]).connect("GND", &[("R1", "1"), ("R2", "2")]);
    let saved = assert_comes_back("a small circuit", &documents_of(&small, None));
    assert_eq!(losses(&saved), []);
    for (what, sample) in [("wires", wired()), ("turned symbols", turned())] {
        let saved = assert_comes_back(what, &documents_of(&sample, None));
        assert_eq!(losses(&saved), [], "{what}");
    }
    let saved = assert_comes_back("several pages", &documents_of(&several_pages(), None));
    let expected = [("references that KiCad wants to end in a number", 1)];
    assert_eq!(losses(&saved), expected);
}

/// KiCad's files do not tell that one word stood for all pins with this number.
#[test]
fn t_kicad_05_names_at_pins_that_share_a_number_come_back_as_drawn_ones() {
    let documents = documents_of(&shared_pins(), None);
    let back = Documents::from(read_again(&documents.save()).item);
    let nets =
        |documents: &Documents| circuit_form::circuit(&documents.circuit(), &documents.footprints)["nets"].take();
    assert_eq!(nets(&documents), nets(&back));
    let drawn: usize = back.circuit().circuit.pages.iter().map(|page| page.labels.len()).sum();
    assert_eq!(drawn, 9, "one at each of three units of three components");
}

#[test]
fn t_kicad_05_a_circuit_and_its_board_read_the_same_again() {
    for sample in [wired(), turned()] {
        assert_comes_back("a board", &documents_of(&sample, Some(sample.board())));
    }
    let mut sample = every_circuit_item();
    // Away from the wire, which has a name already. KiCad keeps only one of two.
    let page = Arc::make_mut(&mut sample.circuit.pages[1]);
    Arc::make_mut(&mut page.supplies[0]).at = Point::um(5_080, 0);
    // Without a footprint, it would be in the circuit only.
    component(&mut sample, "r_2").footprint = sample.circuit.components[0].footprint;
    let mut board = every_board_item(&sample);
    // Another net than the circuit has there, which is the board's own matter.
    board.loose.clear();
    assert_comes_back("every item", &documents_of(&sample, Some(board)));
}

#[test]
fn t_kicad_05_names_that_mean_something_to_kicad_stay_names() {
    let saved = assert_comes_back("names", &documents_of(&strange(), None));
    assert_eq!(losses(&saved), []);
    let saved = documents_of(&hostile(), None).save();
    let expected =
        [("names of nets that mean something else in KiCad", 5), ("fields that are called like those of KiCad", 1)];
    assert_eq!(losses(&saved), expected);
}

#[test]
fn t_kicad_05_every_page_has_a_file_of_its_own() {
    let documents = documents_of(&several_pages(), None);
    let saved = documents.save();
    let sheets: Vec<_> =
        saved.files.iter().map(|file| &*file.path).filter(|path| path.ends_with(".kicad_sch")).collect();
    let expected = [
        "Sample.kicad_sch",
        "Amplifier_left_right.kicad_sch",
        "amplifier_left_right_2.kicad_sch",
        "Amplifier_left_right_3.kicad_sch",
        "_CON.kicad_sch",
    ];
    assert_eq!(sheets, expected);
    let empty = Sample { circuit: empty(), footprints: Vec::new(), ..Sample::new() };
    let saved = assert_comes_back("an empty circuit", &documents_of(&empty, None));
    let paths: Vec<_> = saved.files.iter().map(|file| &*file.path).collect();
    assert_eq!(paths, ["Sample.kicad_pro", "Sample.kicad_sch"]);
}

/// Three pins and three wires, none of which KiCad can put where it is.
#[test]
fn t_kicad_05_what_meets_between_kicads_steps_still_meets() {
    let documents = documents_of(&between_steps(), None);
    let saved = documents.save();
    let moved = losses(&saved);
    assert!(matches!(moved[..], [("places finer than KiCad counts here", _)]), "{moved:?}");
    let back = Documents::from(read_again(&saved).item);
    let nets = |state: &CircuitState| -> BTreeSet<(String, usize)> {
        state.netlist.nets().iter().map(|net| (net.name.to_string(), net.pins.len())).collect()
    };
    let expected = [("MIDDLE".to_owned(), 3), ("Net-(R1-Pad1)".to_owned(), 2)];
    assert_eq!(nets(&documents.circuit()), expected.clone().into());
    assert_eq!(nets(&back.circuit()), expected.into());
}

#[test]
fn t_kicad_05_units_without_a_page_get_a_place_below_the_first_one() {
    let mut sample = Sample::new().with("R", &["R1", "R2"]).connect("A", &[("R1", "1"), ("R2", "1")]);
    component(&mut sample, "R2").units.clear();
    let saved = documents_of(&sample, None).save();
    assert_eq!(losses(&saved), [("that units stand on no page", 1)]);
    let project = read_again(&saved).item;
    let circuit = project.circuit.unwrap();
    let place = |reference: &str| circuit.by_reference(reference).unwrap().units[0].at;
    assert!(place("R1").y > 0 && place("R2").y < 0);
    assert_eq!(circuit.by_reference("R2").unwrap().pins, sample.circuit.by_reference("R2").unwrap().pins);
}

#[test]
fn t_kicad_05_what_the_project_lacks_is_listed() {
    let mut sample = Sample::new().with("R", &["R1", "R2"]);
    component(&mut sample, "R1").symbol = SymbolId::new();
    component(&mut sample, "R2").pins.insert("9".into(), PinUse::Unused);
    component(&mut sample, "R2").units[0].unit = 4;
    let saved = documents_of(&sample, None).save();
    let expected = [
        ("components whose symbol is missing", 1),
        ("nets of pins that their symbol does not have", 1),
        ("units that their symbol does not have", 1),
        ("that units stand on no page", 1),
    ];
    assert_eq!(losses(&saved), expected);
}

#[test]
fn t_kicad_05_a_symbol_reads_the_same_again() {
    for symbol in [two_pins("R", "R"), strange_symbol()] {
        let saved = write_symbol(&symbol, "some words");
        let again = read_symbols(Source { file: "x.kicad_sym", text: &saved.text }).unwrap();
        let [Ok(again)] = &again[..] else { panic!("the library has one symbol, not {again:?}") };
        assert_eq!((again.left_out.as_slice(), again.item.keywords.as_str()), (&[][..], "some words"));
        assert_alike(&symbol.name, &circuit_form::symbol(&symbol), &circuit_form::symbol(&again.item.part));
        assert_eq!(saved.left_out, []);
    }
    let saved = write_symbol(&strange_symbol(), "");
    assert!(!saved.name.contains(['<', '>', ':', '"', '/', '\\', '|', '?', '*']), "{}", saved.name);
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_kicad_05_demo_projects_read_the_same_again() {
    let demos = kicad().join("share/kicad/demos");
    for path in DEMOS {
        assert_comes_back(path, &Documents::from(read_from(&demos.join(path))));
    }
}

#[test]
fn t_kicad_05_the_large_project_is_written_in_time_and_reads_the_same_again() {
    let sample = large::circuit();
    let documents = documents_of(&sample, Some(large::board(&sample)));
    let (circuit, board) = (documents.circuit(), documents.board().unwrap());
    let start = Instant::now();
    write_project("Sample", Some(&circuit), Some(&board), &documents.footprints).unwrap();
    let took = start.elapsed();
    assert!(took < TIME, "it took {took:?}");
    assert_comes_back("the large project", &documents);
}

#[test]
fn t_kicad_05_the_same_circuit_becomes_the_same_files() {
    let sample = several_pages();
    let documents = documents_of(&sample, Some(sample.board()));
    let saved = documents.save();
    assert_eq!(saved, documents.save());
    let table = file(&saved, "sym-lib-table").unwrap();
    assert!(table.contains("\"${KIPRJMOD}/Sample.kicad_sym\""));
    assert!(file(&saved, "Sample.kicad_sym").unwrap().starts_with("(kicad_symbol_lib\n\t(version 20251024)"));
}

/// A component can lack a value, and KiCad has a sign for that on boards.
#[test]
fn t_kicad_05_a_component_without_a_value_stays_without() {
    let sample = Sample::new().with("R", &["R1"]);
    let saved = documents_of(&sample, Some(sample.board())).save();
    assert!(file(&saved, "Sample.kicad_pcb").unwrap().contains("(property \"Value\" \"~\""));
    let project = read_again(&saved).item;
    let values: Vec<&str> = project.circuit.iter().flat_map(|circuit| &circuit.components).map(value).collect();
    assert_eq!((values, project.differences), (vec![""], Vec::new()));
}

fn value(component: &Arc<Component>) -> &str {
    &component.value
}

#[test]
fn t_kicad_05_our_origin_is_that_of_kicad() {
    let sample = wired();
    let saved = documents_of(&sample, Some(sample.board())).save();
    let board = read_again(&saved).item.board.unwrap();
    assert!(board.placements.iter().any(|placement| placement.at == Point::um(10_000, 15_000)));
}
