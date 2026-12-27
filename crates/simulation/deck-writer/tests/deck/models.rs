//! Components that behave like a model.

use std::sync::Arc;

use allsmith_deck_writer::{Deck, DeckError, roles, write};
use allsmith_electronics_model::{
    Behavior, ComponentSimulation, DataSheet, Measurand, ModelOrigin, Quantity, Reading, SimulationModel, TestSetup,
    matching_pins,
    testing::{
        Sample,
        simulating::{diode, double_op_amp, model_from_file, models_from_values, mosfet, regulator, transistor},
    },
};
use allsmith_simulation_state::{PartInBasis, Role, Unit, UsedModel, WhyLeftOut};

use crate::{at_rest, measurement, parts, quantity, rc, state, with_values};

/// Gives a component a model whose pins have the names of its own.
pub fn with_model(mut sample: Sample, reference: &str, model: &SimulationModel) -> Sample {
    if !sample.simulation_models.iter().any(|known| known.id == model.id) {
        sample.simulation_models.push(Arc::new(model.clone()));
    }
    let component = sample.circuit.components.iter_mut().find(|component| component.reference == reference).unwrap();
    let symbol = sample.symbols.iter().find(|symbol| symbol.id == component.symbol).unwrap();
    let copies = matching_pins(model, symbol).unwrap();
    Arc::make_mut(component).simulation = Some(ComponentSimulation::given(model.id, copies));
    sample
}

pub fn sample() -> Sample {
    let mut sample = parts();
    sample.symbols.extend([diode(), transistor(), mosfet(), regulator(), double_op_amp()].map(Arc::new));
    sample
}

fn lines(text: &str) -> Vec<&str> {
    text.lines().collect()
}

/// The lines with components, which are those before the first source.
fn components(deck: &Deck) -> Vec<&str> {
    let end = format!(".ends m{}", deck.basis.models.len());
    let lines = lines(&deck.text).into_iter();
    lines.skip_while(|line| *line != end).skip(1).take_while(|line| !line.starts_with("v1 ")).collect()
}

pub fn from_values(kind: &str) -> SimulationModel {
    models_from_values().into_iter().find(|model| model.name == kind).unwrap()
}

pub fn follower(name: &str) -> SimulationModel {
    let head = format!(".subckt {name} GND IN OUT");
    model_from_file(name, &["GND", "IN", "OUT"], &[&head, "e1 OUT GND IN GND 1", &format!(".ends {name}")])
}

/// A regulator from `VIN` to `OUT` that behaves like this.
pub fn regulated(model: &SimulationModel) -> Sample {
    let sample = with_model(sample().with("AMS1117-3.3", &["U1"]), "U1", model);
    sample.connect("VIN", &[("U1", "3")]).connect("OUT", &[("U1", "2")]).connect("GND", &[("U1", "1")])
}

#[test]
fn t_deck_07_each_model_stands_in_a_part_of_its_own() {
    let [mut first, mut second] = [follower("REG"), follower("REG")];
    (first.name, second.name) = ("Old".into(), "New".into());
    let sample = with_model(sample().with("AMS1117-3.3", &["U1", "U2", "U3"]), "U1", &first);
    let sample = with_model(with_model(sample, "U2", &second), "U3", &first);
    let sample = sample
        .connect("GND", &[("U1", "1"), ("U2", "1"), ("U3", "1")])
        .connect("VIN", &[("U1", "3"), ("U2", "3"), ("U3", "3")])
        .connect("OUT", &[("U1", "2"), ("U2", "2"), ("U3", "2")]);
    let deck = write(&state(&sample), &at_rest()).unwrap();
    let wrapped = |name: &str| {
        let start = lines(&deck.text).iter().position(|line| line.starts_with(&format!(".subckt {name} "))).unwrap();
        let rest = lines(&deck.text).split_off(start);
        let end = rest.iter().position(|line| *line == format!(".ends {name}")).unwrap();
        rest[..=end].iter().map(|line| (*line).to_owned()).collect::<Vec<_>>()
    };
    for name in ["m1", "m2"] {
        let wrapped = wrapped(name);
        let expected = [
            format!(".subckt {name} p1 p2 p3"),
            format!("x1 p1 p2 p3 REG_{name}"),
            format!(".subckt REG_{name} GND IN OUT"),
        ];
        assert_eq!(wrapped[..3], expected);
        assert_eq!(wrapped[wrapped.len() - 2], format!(".ends REG_{name}"));
    }
    assert_eq!(deck.text.matches("\n.subckt m").count(), 2, "a model that is used twice is there once");
    assert_eq!(components(&deck), ["x1 0 n2 n1 m1", "x2 0 n2 n1 m2", "x3 0 n2 n1 m1"]);
    assert_eq!(deck.names.components, ["U1", "U2", "U3"]);

    let used = |name: &str, references: &[&str]| UsedModel {
        name: name.into(),
        origin: ModelOrigin::File,
        lacks: None,
        components: references
            .iter()
            .map(|reference| PartInBasis { component: sample.id_of(reference), reference: (*reference).into() })
            .collect(),
    };
    assert_eq!(deck.basis.models, [used("Old", &["U1", "U3"]), used("New", &["U2"])]);
    assert_eq!(deck.basis.left_out, []);
}

#[test]
fn t_deck_22_what_a_result_rests_on_says_what_a_mosfet_lacks() {
    let complete = from_values("mosfet");
    let mut lacking = from_values("mosfet");
    let Behavior::DataSheet(DataSheet::Mosfet { gate_drain_charge, drain_voltage, .. }) = &mut lacking.behavior else {
        panic!("{lacking:?}")
    };
    (*gate_drain_charge, *drain_voltage) = (None, None);
    let mut sample = sample().with("Q_NMOS", &["Q1", "Q2", "Q3"]);
    for (reference, model) in [("Q1", &lacking), ("Q2", &complete), ("Q3", &lacking)] {
        sample = with_model(sample, reference, model);
        sample = sample.connect("VIN", &[(reference, "1"), (reference, "2")]).connect("GND", &[(reference, "3")]);
    }
    let deck = write(&state(&sample), &at_rest()).unwrap();
    let references = |model: &UsedModel| model.components.iter().map(|part| part.reference.clone()).collect::<Vec<_>>();
    let found: Vec<_> = deck.basis.models.iter().map(|model| (references(model).join(" "), model.lacks)).collect();
    assert_eq!(found, [("Q1 Q3".to_owned(), lacking.behavior.lacks()), ("Q2".to_owned(), None)]);
    assert!(lacking.behavior.lacks().is_some_and(|lacks| lacks.starts_with("the charge between gate and drain")));
}

#[test]
fn t_deck_07_a_model_gets_the_numbers_that_it_asks_for_and_those_that_were_changed() {
    let mut model = model_from_file(
        "REG",
        &["GND", "IN", "OUT"],
        &[".subckt REG GND IN OUT gain=1 delay=1e-6", "e1 OUT GND IN GND {v_out}", ".ends REG"],
    );
    let Behavior::File(text) = &mut model.behavior else { panic!("{model:?}") };
    text.values = [("GAIN".to_owned(), quantity(2.0)), ("V_out".to_owned(), quantity(3.3))].into();
    let sample = with_model(sample().with("AMS1117-3.3", &["U1"]), "U1", &model).connect("VIN", &[("U1", "3")]);
    let deck = write(&state(&sample), &TestSetup { zero: Some("VIN".into()), sources: vec![], ..at_rest() }).unwrap();
    assert_eq!(lines(&deck.text)[1..4], [".subckt m1 p1 p2 p3", "x1 p1 p2 p3 REG_m1 gain=2e0", ".param v_out=3.3e0"]);

    let refused = |values: &[(&str, Quantity)]| {
        let mut sample = sample.clone();
        let Behavior::File(text) = &mut Arc::make_mut(&mut sample.simulation_models[0]).behavior else { panic!() };
        text.values = values.iter().map(|(name, value)| ((*name).to_owned(), *value)).collect();
        let setup = TestSetup { zero: Some("VIN".into()), sources: vec![], ..at_rest() };
        write(&state(&sample), &setup).unwrap_err().to_string()
    };
    assert!(refused(&[]).ends_with("it needs a number for v_out"), "{}", refused(&[]));
    let unknown = refused(&[("v_out", quantity(1.0)), ("size", quantity(1.0))]);
    assert!(unknown.ends_with("it knows no value size"), "{unknown}");
}

#[test]
fn t_deck_08_nets_stand_in_the_order_of_the_models_pins() {
    let sample = with_model(sample().with("BC847", &["Q1"]), "Q1", &from_values("bipolar transistor"));
    let sample = sample.connect("VIN", &[("Q1", "2")]).connect("BASE", &[("Q1", "1")]).connect("GND", &[("Q1", "3")]);
    let deck = write(&state(&sample), &at_rest()).unwrap();
    assert_eq!(components(&deck), ["x1 n2 n1 0 m1"], "1 is B, 2 is C and 3 is E, but the model begins with C");
    assert_eq!(deck.basis.models[0].origin, ModelOrigin::DataSheet);
}

#[test]
fn t_deck_08_pins_without_a_partner_or_a_net_stay_open() {
    let sample = with_model(sample().with("AMS1117-3.3", &["U1"]), "U1", &from_values("linear regulator"));
    let mut sample = sample.connect("VIN", &[("U1", "3")]).connect("GND", &[("U1", "1")]);
    let deck = write(&state(&sample), &at_rest()).unwrap();
    assert_eq!(components(&deck), ["ropen1 open1 0 1e9", "x1 n1 0 open1 m1"], "pin 2 has no net");

    let component = Arc::make_mut(&mut sample.circuit.components[0]);
    let Some(ComponentSimulation::Model { copies, .. }) = &mut component.simulation else { panic!("{component:?}") };
    copies[0].remove("GND");
    let deck = write(&state(&sample), &at_rest()).unwrap();
    assert_eq!(components(&deck), ["ropen1 open1 0 1e9", "ropen2 open2 0 1e9", "x1 n1 open1 open2 m1"]);

    let alone = with_model(crate::models::sample().with("D", &["D1"]), "D1", &from_values("diode"));
    let with_supply = with_values(alone.with("R", &["R1"]), &[("R1", "1k")]);
    let with_supply = with_supply.connect("VIN", &[("R1", "1")]).connect("GND", &[("R1", "2")]);
    let deck = write(&state(&with_supply), &at_rest()).unwrap();
    assert_eq!(components(&deck), ["r1 n1 0 1e3"], "nothing is connected to D1");
}

#[test]
fn t_deck_09_each_half_of_a_double_op_amp_gets_a_copy() {
    let sample = with_model(sample().with("LM358", &["U1"]), "U1", &from_values("op amp"));
    let sample = sample
        .connect("VIN", &[("U1", "8")])
        .connect("GND", &[("U1", "4")])
        .connect("IN", &[("U1", "3")])
        .connect("OUT", &[("U1", "1"), ("U1", "2")]);
    let deck = write(&state(&sample), &at_rest()).unwrap();
    let expected = [
        "x1 n1 n2 n3 0 n2 m1",
        "ropen1 open1 0 1e9",
        "ropen2 open2 0 1e9",
        "ropen3 open3 0 1e9",
        "x2 open1 open2 n3 0 open3 m1",
        "rheld1 n1 0 1e9",
    ];
    assert_eq!(components(&deck)[..5], expected[..5], "IN+, IN-, V+, V- and OUT");
    assert!(lines(&deck.text).contains(&expected[5]), "an input holds nothing: {}", deck.text);
    assert_eq!(deck.basis.held, ["IN".into()]);
    assert_eq!(deck.names.components, ["U1", "U1"]);
    assert_eq!(deck.basis.models[0].components.len(), 1);
}

#[test]
fn t_deck_09_both_halves_take_their_supply_through_the_same_pin() {
    let sample = with_model(sample().with("LM358", &["U1"]), "U1", &from_values("op amp"));
    let sample = sample.connect("VIN", &[("U1", "8")]).connect("GND", &[("U1", "4")]);
    let of = |measurand| vec![measurement(measurand, Reading::AtRest)];
    let setup = TestSetup { measurements: of(Measurand::Current("U1.8".into())), ..at_rest() };
    let deck = write(&state(&sample), &setup).unwrap();
    let copies: Vec<&str> = components(&deck).into_iter().filter(|line| line.starts_with('x')).collect();
    assert_eq!(components(&deck)[0], "vp1 n1 p1 dc 0", "its current is that of both");
    assert_eq!(copies, ["x1 open1 open2 p1 0 open3 m1", "x2 open4 open5 p1 0 open6 m1"]);

    let deck = write(&state(&sample), &TestSetup { measurements: of(Measurand::Current("U1.7".into())), ..at_rest() });
    let deck = deck.unwrap();
    assert_eq!(components(&deck)[0], "vp1 p1 0 dc 0", "nothing flows into a pin without a net");
    let power = TestSetup { measurements: of(Measurand::Power("U1".into())), ..at_rest() };
    assert_eq!(write(&state(&sample), &power).unwrap().names.pins.len(), 8);
}

#[test]
fn t_deck_06_what_a_model_holds_depends_on_its_kind() {
    for (kind, symbol, pins, held) in [
        ("diode", "D", ["2", "1"], false),
        ("mosfet", "Q_NMOS", ["1", "3"], true),
        ("capacitor", "C", ["1", "2"], true),
        ("inductor", "L", ["1", "2"], false),
    ] {
        let mut sample = sample();
        let mut mosfet = transistor();
        mosfet.name = "Q_NMOS".into();
        for (pin, name) in mosfet.units[0].pins.iter_mut().zip(["G", "D", "S"]) {
            pin.name = name.into();
        }
        sample.symbols.push(Arc::new(mosfet));
        let sample = with_model(sample.with(symbol, &["X1"]), "X1", &from_values(kind));
        let sample = sample.connect("NET", &[("X1", pins[0])]).connect("GND", &[("X1", pins[1])]);
        let deck = write(&state(&sample), &TestSetup { sources: vec![], ..at_rest() }).unwrap();
        assert_eq!(deck.basis.held.contains(&"NET".into()), held, "{kind}: {}", deck.text);
    }
}

#[test]
fn a305_a_part_that_was_left_out_on_purpose_is_only_counted() {
    let mut sample = rc().with("MCU", &["U1", "U2"]);
    for component in &mut sample.circuit.components[2..] {
        Arc::make_mut(component).simulation = Some(ComponentSimulation::LeftOut);
    }
    let deck = write(&state(&sample), &at_rest()).unwrap();
    assert_eq!((deck.basis.left_out, deck.basis.nothing_to_simulate), (vec![], 2));
}

#[test]
fn a_model_that_the_project_has_lost_leaves_its_component_out() {
    let sample = with_model(sample().with("D", &["D1"]).with("R", &["R1"]), "D1", &from_values("diode"));
    let sample = with_values(sample.connect("VIN", &[("R1", "1")]).connect("GND", &[("R1", "2")]), &[("R1", "1k")]);
    let mut state = state(&sample);
    state.simulation_models.clear();
    let deck = write(&state, &at_rest()).unwrap();
    assert_eq!(deck.basis.left_out[0].reason, WhyLeftOut::NoModel);
}

#[test]
fn t_deck_16_a_model_that_was_changed_by_hand_is_refused() {
    for (added, line) in [(".control", 3), (".include secrets.lib", 3), ("u1 nand(2) a b c d", 2)] {
        let mut model = follower("REG");
        let Behavior::File(text) = &mut model.behavior else { panic!("{model:?}") };
        text.lines.insert(line - 1, added.into());
        if line == 3 {
            // Behind the part, where a run would find it.
            let added = text.lines.remove(line - 1);
            text.lines.push(added);
        }
        let sample = with_model(sample().with("AMS1117-3.3", &["U1"]), "U1", &model).connect("VIN", &[("U1", "3")]);
        let setup = TestSetup { zero: Some("VIN".into()), sources: vec![], ..at_rest() };
        let refused = write(&state(&sample), &setup).unwrap_err();
        let DeckError::ModelRefused { model, line, statement, .. } = refused else { panic!("{refused:?}") };
        assert_eq!((&*model, line.is_some()), ("REG", true), "{added}");
        assert!(statement.contains(added.split(' ').next().unwrap()), "{statement}");
    }

    let mut model = follower("REG");
    let Behavior::File(text) = &mut model.behavior else { panic!("{model:?}") };
    text.lines[0] = ".subckt REG IN GND OUT".into();
    let sample = with_model(sample().with("AMS1117-3.3", &["U1"]), "U1", &model).connect("VIN", &[("U1", "3")]);
    let setup = TestSetup { zero: Some("VIN".into()), sources: vec![], ..at_rest() };
    let refused = write(&state(&sample), &setup).unwrap_err();
    assert!(refused.to_string().contains("its pins are GND, IN, OUT"), "{refused}");
}

#[test]
fn t_deck_16_a_line_that_the_simulator_refuses_leads_to_its_model() {
    let [mut first, mut second] = [follower("REG"), follower("REG")];
    (first.name, second.name) = ("Old".into(), "New".into());
    let sample = with_model(sample().with("AMS1117-3.3", &["U1", "U2"]), "U1", &first);
    let sample = with_model(sample, "U2", &second).connect("VIN", &[("U1", "3"), ("U2", "3")]);
    let setup = TestSetup { zero: Some("VIN".into()), sources: vec![], ..at_rest() };
    let deck = write(&state(&sample), &setup).unwrap();
    let refused = |line| deck.refused_at(line, "it falls").map(|error| error.to_string());
    let place = |wanted: &str| 1 + lines(&deck.text).iter().position(|line| line.starts_with(wanted)).unwrap();
    for (begin, end, name) in [(".subckt m1 ", ".ends m1", "Old"), (".subckt m2 ", ".ends m2", "New")] {
        let expected = Some(format!("the simulation model {name} cannot be used: it falls"));
        assert!((place(begin)..place(end)).all(|line| refused(line) == expected), "{name}");
    }
    let DeckError::ModelRefused { statement, .. } = deck.refused_at(place("e1 "), "").unwrap() else { panic!() };
    assert_eq!(statement, "e1 OUT GND IN GND 1");
    for line in [0, place(".ends m2") + 1, usize::MAX] {
        assert_eq!(refused(line), None, "{line}");
    }
}

#[test]
fn each_component_says_how_it_is_simulated() {
    let sample = sample().with("R", &["R1", "R2", "R3", "R4"]).with("C", &["C1"]).with("L", &["L1"]);
    let sample = sample.with("D", &["D1", "D2"]).with("Conn", &["J1"]);
    let values = [("R1", "4k7"), ("R2", "DNP"), ("R3", "1k"), ("R4", "1k"), ("C1", "100n"), ("L1", "10uH")];
    let mut sample = with_model(with_values(sample, &values), "D2", &from_values("diode"));
    Arc::make_mut(&mut sample.circuit.components[2]).fitted = false;
    Arc::make_mut(&mut sample.circuit.components[3]).simulation = Some(ComponentSimulation::LeftOut);
    let shown = roles(&state(&sample));
    let expected = [
        ("R1", Role::Value { value: 4_700.0, unit: Unit::Ohms }),
        ("R2", Role::LeftOut { reason: WhyLeftOut::ValueUnreadable }),
        ("R3", Role::NothingToSimulate),
        ("R4", Role::NothingToSimulate),
        ("C1", Role::Value { value: 1e-7, unit: Unit::Farads }),
        ("L1", Role::Value { value: 1e-5, unit: Unit::Henries }),
        ("D1", Role::LeftOut { reason: WhyLeftOut::NoModel }),
        ("D2", Role::Model),
        ("J1", Role::NothingToSimulate),
    ];
    let shown: Vec<_> = shown.iter().map(|shown| (&*shown.part.reference, shown.role)).collect();
    assert_eq!(shown, expected);
}
