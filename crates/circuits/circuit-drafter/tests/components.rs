//! What components say about themselves, their units, and the names of their nets.

mod common;

use std::collections::BTreeMap;

use allsmith_circuit_drafter::{CircuitStep, ComponentChange, DraftError, NewComponent};
use allsmith_doc_model::{Command, DocError};
use allsmith_electronics_model::*;

use common::*;

fn change(component: &str, change: ComponentChange) -> CircuitStep {
    CircuitStep::ChangeComponent(ComponentChange { component: component.into(), ..change })
}

fn fields(fields: &[(&str, Option<&str>)]) -> BTreeMap<String, Option<String>> {
    fields.iter().map(|(name, text)| ((*name).to_owned(), text.map(str::to_owned))).collect()
}

#[test]
fn a_component_changes_only_what_is_given() {
    let mut bench = Bench::new(sample().connect("SDA", &[("R1", "1")]));
    bench.project.footprints.retain(|footprint| footprint.name != "Pins_1x02");
    bench.library.footprints.iter_mut().for_each(|footprint| footprint.presence.in_placement = false);
    let (before, id) = (bench.component("R1").clone(), bench.component("R1").id.to_string());
    let maker = [("Maker", Some("Yageo")), ("Number", Some("RC0603"))];
    let first = ComponentChange {
        reference: Some("R7".into()),
        value: Some("10k".into()),
        fitted: Some(false),
        in_bill: Some(false),
        fields: fields(&maker),
        ..ComponentChange::default()
    };
    let second = ComponentChange {
        footprint: Some(LibraryRef::new("Samples", "Pins_1x02")),
        fields: fields(&[("Maker", None), ("Height", Some("0.5"))]),
        ..ComponentChange::default()
    };
    bench.change(&[change(&id, first), change("r7", second)]);
    let expected = Component {
        reference: "R7".into(),
        value: "10k".into(),
        footprint: Some(bench.project.footprints.iter().find(|it| it.name == "Pins_1x02").unwrap().id),
        fitted: false,
        presence: Presence { in_bill: false, ..before.presence },
        fields: [("Height", "0.5"), ("Number", "RC0603")].map(|(name, text)| (name.into(), text.into())).into(),
        ..before
    };
    assert_eq!(*bench.component("R7"), expected, "a new footprint leaves the rest as it is");

    let same = ComponentChange { value: Some("10k".into()), fitted: Some(false), ..ComponentChange::default() };
    assert_eq!(bench.draft(&[change("R7", same)]), Ok(vec![]));
}

#[test]
fn a_component_without_a_reference_gets_the_first_free_number() {
    let mut bench = Bench::new(sample());
    let named = |reference: &str| ComponentChange { reference: Some(reference.into()), ..ComponentChange::default() };
    bench.change(&[change("R1", named("R9")), change("R2", named("")), resistors(1)]);
    let components = bench.circuit().components.iter();
    assert_eq!(components.map(|it| it.reference.as_str()).collect::<Vec<_>>(), ["U1", "R9", "R1", "R2"]);

    let taken = DraftError::Refused(DocError::ReferenceTaken { reference: "u1".into() });
    assert_eq!(bench.draft(&[change("R9", named("u1"))]), Err(taken));
    let control = "must not contain control characters";
    assert_eq!(bench.draft(&[change("R9", named("R\n1"))]), Err(refused("edits[0].reference", control)));
    let missing = DraftError::Refused(DocError::NotFound { what: "component", id: "R3".into() });
    assert_eq!(bench.draft(&[change("R3", named("R4"))]), Err(missing));
    let footprint = Some(LibraryRef::new("Samples", "R_0402"));
    let unknown = change("R1", ComponentChange { footprint, ..ComponentChange::default() });
    assert_eq!(bench.draft(&[unknown]), Err(DraftError::Parts("no footprint Samples:R_0402".into())));
}

fn with_gates(at: Option<Point>, unit: u16) -> Bench {
    let mut bench = Bench::empty();
    bench.library.symbols.push(gates());
    bench.change(&[add([NewComponent { at, unit, mirrored: true, ..part("Device:Gates") }])]);
    bench
}

fn place(unit: u16, page: Option<PageId>, at: Option<At>) -> CircuitStep {
    CircuitStep::Place { component: "U1".into(), unit, page, at: at.map(point), turn: None, mirrored: None }
}

#[test]
fn units_come_onto_the_page_one_by_one() {
    let mut bench = with_gates(Some(point((50_800, 101_600))), 2);
    let first = UnitPlace {
        unit: 2,
        page: bench.first_page().id,
        at: point((50_800, 101_600)),
        turn: Turn::None,
        mirrored: true,
        reference_text: None,
        value_text: None,
    };
    assert_eq!(bench.component("U1").units, [first], "the others wait");
    bench.change(&[connect("OUT", &["U1.1"]), place(1, None, Some((76_200, 101_600)))]);
    let second = UnitPlace { unit: 1, at: point((76_200, 101_600)), mirrored: false, ..first };
    assert_eq!((&bench.component("U1").units[..], bench.pins_on("OUT")), (&[first, second][..], "U1.1".into()));

    let needed = "is needed, because unit 3 of U1 stands on no page yet";
    assert_eq!(bench.draft(&[place(3, None, None)]), Err(refused("edits[0].at", needed)));
    let unknown = "the symbol has no unit 4";
    assert_eq!(bench.draft(&[place(4, None, Some((0, 0)))]), Err(refused("edits[0].unit", unknown)));
    let elsewhere = place(3, Some(PageId::new()), Some((0, 0)));
    assert_eq!(bench.draft(&[elsewhere]), Err(refused("edits[0].page", "is not a page of this circuit")));

    let new = |unit| add([NewComponent { at: Some(Point::ORIGIN), unit, ..part("Device:Gates") }]);
    assert_eq!(bench.draft(&[new(4)]), Err(refused("edits[0].components[0].unit", unknown)));
    assert_eq!(bench.draft(&[new(0)]), Err(refused("edits[0].components[0].unit", "must be counted from 1")));
}

#[test]
fn a_component_goes_when_its_last_unit_goes() {
    let mut bench = with_gates(None, 1);
    assert_eq!(bench.component("U1").units.len(), 3);
    bench.change(&[connect("IN", &["U1.1", "U1.3"])]);
    let unit = |unit: u16| format!("unit:{}:{unit}", bench.component("U1").id);
    let [first, second, third] = [unit(1), unit(2), unit(3)];
    bench.change(&[delete(&[&first])]);
    assert_eq!(bench.component("U1").units.iter().map(|place| place.unit).collect::<Vec<_>>(), [2, 3]);
    assert_eq!(bench.written("U1"), "3: IN", "a name goes with the only unit that shows its pin");
    bench.change(&[delete(&[&second, &third])]);
    assert!(bench.circuit().components.is_empty());
}

#[test]
fn a_reference_moves_all_units_and_waits_for_the_first() {
    let mut bench = with_gates(None, 1);
    let places = |bench: &Bench| bench.component("U1").units.iter().map(|place| place.at).collect::<Vec<_>>();
    let before = places(&bench);
    bench.change(&[move_by(&["U1"], (1_270, 0))]);
    assert_eq!(places(&bench), before.iter().map(|at| *at + Point::um(1_270, 0)).collect::<Vec<_>>());

    let mut bench = Bench::empty();
    bench.library.symbols.push(gates());
    let steps = [add([part("Device:Gates")]), move_by(&["U1"], (1_270, 0))];
    assert_eq!(bench.draft(&steps), Err(refused("edits[1].items[0]", "U1 stands on no page yet")));
}

#[test]
fn pins_are_left_open_until_a_name_comes() {
    let mut bench = Bench::new(sample().connect("SDA", &[("R1", "1")]));
    bench.change(&[leave_open(&["R1.1", "U1.SCL"])]);
    assert_eq!((bench.written("R1"), bench.written("U1")), ("1: unused".into(), "4: unused".into()));
    assert_eq!(bench.draft(&[leave_open(&["R1.1"])]), Ok(vec![]), "it is so already");
    bench.change(&[connect("SDA", &["R1.1"]), disconnect(&["U1.4"])]);
    assert_eq!((bench.written("R1"), bench.written("U1")), ("1: SDA".into(), String::new()));

    bench.draw([(R1_1, (60_960, 105_410))]);
    let held = refused("edits[0].pins[1]", "R1.1 is connected by a wire, which has to be deleted");
    assert_eq!(bench.draft(&[leave_open(&["R1.2", "R1.1"])]), Err(held));
    assert_eq!(bench.draft(&[leave_open(&[])]), Err(refused("edits[0].pins", "must not be empty")));
}

fn rename(from: &str, to: &str, joins: bool) -> CircuitStep {
    CircuitStep::RenameNet { from: from.into(), to: to.into(), joins }
}

#[test]
fn a_net_gets_another_name_wherever_it_stands() {
    let mut bench = Bench::new(sample().connect("SDA", &[("R1", "1"), ("U1", "3")]).connect("SCL", &[("R2", "1")]));
    bench.change(&[rename("SDA", "DATA", false), connect("DATA", &["R2.2"])]);
    assert_eq!((bench.pins_on("DATA"), bench.pins_on("SDA")), ("R1.1 R2.2 U1.3".into(), String::new()));
    assert_eq!(bench.draft(&[rename("DATA", "DATA", false)]), Ok(vec![]));

    let join = DocError::NetsWouldJoin { names: ["DATA".into(), "SCL".into()] };
    assert_eq!(bench.draft(&[rename("DATA", "SCL", false)]), Err(DraftError::Refused(join)));
    let missing = DocError::NotFound { what: "net", id: "SDA".into() };
    assert_eq!(bench.draft(&[rename("SDA", "SCL", true)]), Err(DraftError::Refused(missing)));
    assert_eq!(bench.draft(&[rename("DATA", " ", false)]), Err(refused("edits[0].to", "must not be empty")));
    bench.change(&[rename("DATA", "SCL", true), disconnect(&["R2.2"])]);
    assert_eq!(bench.pins_on("SCL"), "R1.1 R2.1 U1.3");
}

#[test]
fn a_net_that_nobody_named_can_get_a_name() {
    let mut bench = Bench::new(sample().connect("SCL", &[("U1", "4")]));
    bench.draw(run(&[R1_1, (50_800, 120_650), (76_200, 120_650), (76_200, 105_410)]));
    let name = bench.connected().into_iter().find(|(_, pins)| pins.len() == 2).expect("a wire connects two pins").0;
    let mut named = bench.clone();
    named.change(&[rename(&name, "SDA", false)]);
    assert_eq!((named.pins_on("SDA"), named.written("R1")), ("R1.1 R2.1".into(), "1: SDA".into()));

    let join = DocError::NetsWouldJoin { names: ["SCL".into(), name.clone()] };
    assert_eq!(bench.draft(&[rename("SCL", &name, false)]), Err(DraftError::Refused(join)));
    bench.change(&[rename("SCL", &name, true)]);
    assert_eq!(bench.pins_on(&name), "R1.1 R2.1 U1.4", "it keeps the name although another pin has it, too");
}

#[test]
fn steps_see_what_the_ones_before_them_did() {
    let mut bench = Bench::empty();
    let page = bench.first_page().id;
    let at = |at: At| NewComponent { at: Some(point(at)), ..part("Device:R") };
    let wires = vec![[(50_800, 105_410), (50_800, 120_650), (76_200, 120_650), (76_200, 105_410)].map(point).into()];
    let steps = [
        add([at((50_800, 101_600)), at((76_200, 101_600)), at((101_600, 101_600))]),
        CircuitStep::AddWires { page, wires },
        connect("SDA", &["R1.1"]),
        rename("SDA", "SCL", false),
        // On the net by the wire, so no name is written here.
        connect("SCL", &["R3.1"]),
        turn(&["R2"], Turn::Half, false, (76_200, 101_600)),
        delete(&["R3"]),
        add([at((101_600, 101_600))]),
    ];
    let commands = bench.change(&steps);
    assert_eq!(["R1", "R2", "R3"].map(|name| bench.written(name)), ["1: SCL", "", ""]);
    assert_eq!(bench.pins_on("SCL"), "R1.1 R2.1");
    let Some(Command::EditCircuit { edits, .. }) = commands.last() else { panic!("the circuit is edited") };
    let count = |is_wanted: fn(&CircuitEdit) -> bool| edits.iter().filter(|edit| is_wanted(edit)).count();
    assert_eq!(count(|edit| matches!(edit, CircuitEdit::AddComponent { .. })), 3, "R3 is added only once: {edits:?}");
    let later = count(|edit| matches!(edit, CircuitEdit::SetUnits { .. } | CircuitEdit::SetPins { .. }));
    assert_eq!(later, 0, "they come as they are in the end: {edits:?}");
}
