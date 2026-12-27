//! Test setups that are saved with a circuit.

use std::{collections::BTreeMap, sync::Arc};

use allsmith_doc_checks::DocError;
use allsmith_electronics_model::{
    apply::{edited_circuit, renumbered_circuit},
    testing::{
        Sample,
        simulating::{diode, every_test_setup, models_from_values},
    },
    *,
};
use serde_json::{Value, json};

fn sample() -> Sample {
    let sample = Sample::new().with("R", &["R1", "R2"]).with("MCU", &["U1"]);
    sample.connect("OUT", &[("R1", "1"), ("R2", "2")]).connect("GND", &[("R1", "2")])
}

fn edited(sample: &Sample, circuit: &Circuit, edits: &[CircuitEdit]) -> Result<Circuit, DocError> {
    edited_circuit(circuit, sample.catalog(), edits)
}

fn set(setup: &SavedSetup) -> CircuitEdit {
    CircuitEdit::SetTestSetup { test_setup: setup.clone() }
}

/// The sample with every test setup, and the text of them.
fn with_setups() -> (Sample, Circuit) {
    let sample = sample();
    let edits: Vec<CircuitEdit> = every_test_setup().iter().map(set).collect();
    let circuit = edited(&sample, &sample.circuit, &edits).unwrap();
    (sample, circuit)
}

fn text(circuit: &Circuit) -> String {
    serde_json::to_string(&circuit.test_setups).unwrap()
}

#[test]
fn t_elec_20_test_setups_come_change_and_go_without_touching_the_schematic() {
    let sample = sample();
    let [first, second] = &every_test_setup()[..2] else { panic!("there are more") };
    let names = |circuit: &Circuit| {
        let names = circuit.test_setups.iter().map(|setup| setup.name.clone()).collect::<Vec<_>>();
        let without = Circuit { test_setups: Vec::new(), ..circuit.clone() };
        assert_eq!(without, sample.circuit, "nothing else has changed");
        names
    };
    let one = edited(&sample, &sample.circuit, &[set(first)]).unwrap();
    assert_eq!(names(&one), ["Switching on"]);
    let two = edited(&sample, &one, &[set(second)]).unwrap();
    assert_eq!(names(&two), ["Switching on", "Filter"]);
    let renamed = SavedSetup { name: "Start".into(), ..first.clone() };
    let changed = edited(&sample, &two, &[set(&renamed)]).unwrap();
    assert_eq!(names(&changed), ["Start", "Filter"], "it stays where it was");
    let left = edited(&sample, &changed, &[CircuitEdit::DeleteTestSetup { test_setup: first.id }]).unwrap();
    assert_eq!(names(&left), ["Filter"]);
    let none = edited(&sample, &left, &[CircuitEdit::DeleteTestSetup { test_setup: second.id }]).unwrap();
    assert_eq!(none, sample.circuit);
    let missing = edited(&sample, &none, &[CircuitEdit::DeleteTestSetup { test_setup: second.id }]).unwrap_err();
    assert_eq!(missing, DocError::NotFound { what: "test setup", id: second.id.to_string() });
}

#[test]
fn t_elec_21_test_setups_follow_a_net_that_gets_another_name() {
    let (sample, circuit) = with_setups();
    let rename = CircuitEdit::RenameNet { from: "OUT".into(), to: "VOUT".into(), joins: false };
    let renamed = edited(&sample, &circuit, &[rename]).unwrap();
    assert_eq!(text(&renamed), text(&circuit).replace(r#""net":"OUT""#, r#""net":"VOUT""#));
    let zero = CircuitEdit::RenameNet { from: "GND".into(), to: "0V".into(), joins: false };
    let renamed = edited(&sample, &circuit, &[zero]).unwrap();
    assert_eq!(renamed.test_setups[0].setup.zero, Some("0V".into()));
    assert!(Arc::ptr_eq(&renamed.test_setups[1], &circuit.test_setups[1]), "it says nothing about GND");
}

#[test]
fn t_elec_21_test_setups_follow_a_component_that_gets_another_name() {
    let (sample, circuit) = with_setups();
    let rename = |of: &str, to: &str| {
        let component = circuit.by_reference(of).unwrap();
        let details = Details { reference: to.into(), ..component.details() };
        edited(&sample, &circuit, &[CircuitEdit::SetDetails { component: component.id, details }]).unwrap()
    };
    let expected = text(&circuit).replace("U1.", "U7.");
    assert_eq!(text(&rename("U1", "U7")), expected);
    let expected = text(&circuit).replace("R1.", "R10.").replace(r#":"R1""#, r#":"R10""#);
    assert_eq!(text(&rename("R1", "R10")), expected);
    assert_eq!(text(&rename("R2", "R20")), text(&circuit), "none of them names R2");
}

#[test]
fn t_elec_21_test_setups_and_models_follow_pins_that_get_other_numbers() {
    let mut sample = sample();
    sample.symbols.push(diode().into());
    sample.simulation_models.push(models_from_values().remove(0).into());
    let mut sample = sample.with("D", &["D1"]).connect("OUT", &[("D1", "1")]);
    let model = &sample.simulation_models[0];
    let copies = matching_pins(model, sample.symbol("D")).unwrap();
    Arc::make_mut(&mut sample.circuit.components[3]).simulation =
        Some(ComponentSimulation::Model { model: model.id, copies });
    let mut setup = every_test_setup().remove(0);
    setup.setup.currents = vec!["D1.1".into(), "d1.2".into(), "R1.1".into()];
    sample.circuit.test_setups = vec![setup.into()];

    let swapped = BTreeMap::from([("1".to_owned(), "2".to_owned()), ("2".to_owned(), "1".to_owned())]);
    let changed = renumbered_circuit(&sample.circuit, sample.symbol("D").id, &swapped).unwrap();
    let component = changed.by_reference("D1").unwrap();
    assert_eq!(component.pins.keys().collect::<Vec<_>>(), ["2"]);
    let Some(ComponentSimulation::Model { copies, .. }) = &component.simulation else { panic!("{component:?}") };
    assert_eq!(copies[0], BTreeMap::from([("A".to_owned(), "1".to_owned()), ("K".to_owned(), "2".to_owned())]));
    assert_eq!(changed.test_setups[0].setup.currents, ["D1.2", "d1.1", "R1.1"]);
    assert_eq!(renumbered_circuit(&sample.circuit, sample.symbol("C").id, &swapped), None);
}

#[test]
fn t_elec_22_a_test_setup_stays_when_what_it_names_is_gone() {
    let (sample, circuit) = with_setups();
    let components = ["R1", "U1"].map(|reference| circuit.by_reference(reference).unwrap().id).into();
    let delete = CircuitEdit::Delete {
        components,
        wires: Vec::new(),
        labels: Vec::new(),
        supplies: Vec::new(),
        texts: Vec::new(),
    };
    let left = edited(&sample, &circuit, &[delete]).unwrap();
    assert_eq!(left.test_setups, circuit.test_setups);
}

#[test]
fn t_elec_23_a_wrong_test_setup_is_refused_with_its_field() {
    let sample = sample();
    let saved = every_test_setup();
    let many: Vec<[f64; 2]> = (0..10_001).map(|point| [f64::from(point), 0.0]).collect();
    let limits = json!({ "at_least": 2, "at_most": 1 });
    type Case = (&'static str, usize, Box<dyn Fn(&mut Value)>);
    let cases: Vec<Case> = vec![
        ("name", 0, Box::new(|saved| saved["name"] = json!(""))),
        ("shown[0]", 0, Box::new(|saved| saved["shown"] = json!([{ "current": "R1" }]))),
        ("setup.calculation.duration", 0, Box::new(|saved| saved["setup"]["calculation"]["duration"] = json!(0))),
        ("setup.calculation.to", 1, Box::new(|saved| saved["setup"]["calculation"]["to"] = json!(0.5))),
        ("setup.measurements[1].at_most", 0, {
            Box::new(move |saved| {
                let Value::Object(limits) = &limits else { panic!("{limits}") };
                saved["setup"]["measurements"][1].as_object_mut().unwrap().extend(limits.clone());
            })
        }),
        ("setup.sources[1].name", 0, Box::new(|saved| saved["setup"]["sources"][1]["name"] = json!("battery"))),
        ("setup.sources[3].gives.current.points", 0, {
            Box::new(move |saved| saved["setup"]["sources"][3]["gives"]["current"]["points"] = json!(many))
        }),
        ("setup.sources[3].gives.current.points[1]", 0, {
            Box::new(|saved| {
                saved["setup"]["sources"][3]["gives"]["current"]["points"] = json!([[1, 0], [0.5, 0]]);
            })
        }),
    ];
    for (expected, which, change) in cases {
        let mut wrong = serde_json::to_value(&saved[which]).unwrap();
        change(&mut wrong);
        let wrong: SavedSetup = serde_json::from_value(wrong).unwrap();
        let Err(DocError::SetupInvalid { field, .. }) = edited(&sample, &sample.circuit, &[set(&wrong)]) else {
            panic!("{expected}")
        };
        assert!(field.starts_with(&format!("edits[0].test_setup.{expected}")), "{field} instead of {expected}");
    }
    let endless = serde_json::to_string(&saved[0]).unwrap().replace("0.01", "1e999");
    assert!(serde_json::from_str::<SavedSetup>(&endless).is_err(), "no number is endless");
}

#[test]
fn a_variation_is_checked_without_a_circuit() {
    let [first, ..] = &every_test_setup()[2..] else { panic!("there are more") };
    let with = |variation: Value| {
        let mut setup = serde_json::to_value(&first.setup).unwrap();
        setup["variation"] = variation;
        serde_json::from_value::<TestSetup>(setup).unwrap()
    };
    let sweep = |of: Value, values: Value| json!({ "type": "sweep", "of": of, "values": values });
    let of_r1 = || json!({ "component": "R1" });
    let range = |from: f64, to: f64, count: u16| json!({ "range": { "from": from, "to": to, "count": count } });
    let heat = |values: Value| json!({ "type": "temperatures", "values": values });
    let random = |runs: u16| json!({ "type": "tolerances", "way": { "type": "random", "runs": runs } });
    let values: Vec<f64> = (0..51).map(f64::from).collect();
    for fine in [
        sweep(of_r1(), json!({ "list": [1] })),
        sweep(of_r1(), json!({ "list": values[..50] })),
        sweep(json!({ "source": "input" }), range(5.0, 0.0, 50)),
        heat(json!({ "list": [-55, 175] })),
        random(1000),
        json!({ "type": "tolerances", "way": { "type": "extremes" }, "of": { "resistors": 0 } }),
    ] {
        with(fine).check().unwrap();
    }
    for (field, wrong) in [
        ("values.list", sweep(of_r1(), json!({ "list": [] }))),
        ("values.list", sweep(of_r1(), json!({ "list": values }))),
        ("values.range.count", sweep(of_r1(), range(1.0, 2.0, 51))),
        ("values.range.count", sweep(of_r1(), range(1.0, 2.0, 1))),
        ("values.range.to", sweep(of_r1(), range(1.0, 1.0, 5))),
        ("of.source", sweep(json!({ "source": "R1" }), range(1.0, 2.0, 5))),
        ("values.list", heat(json!({ "list": values[..21] }))),
        ("values", heat(json!({ "list": [20, 176] }))),
        ("way.runs", random(1001)),
        ("way.runs", random(0)),
        ("of.capacitors", json!({ "type": "tolerances", "way": { "type": "extremes" }, "of": { "capacitors": 100 } })),
    ] {
        let Err(DocError::InvalidArgs { field: found, .. }) = with(wrong).check() else { panic!("{field}") };
        assert_eq!(found, format!("variation.{field}"));
    }
}

#[test]
fn a_range_has_both_its_ends_exactly() {
    let range = |from: f64, to: f64, count| {
        let [from, to] = [from, to].map(|value| Quantity::try_from(value).unwrap());
        Series::Range { from, to, count }.values()
    };
    assert_eq!(range(1000.0, 2000.0, 5), [1000.0, 1250.0, 1500.0, 1750.0, 2000.0]);
    assert_eq!(range(-0.1, 0.3, 2), [-0.1, 0.3]);
    let fine = range(0.1, 0.7, 50);
    assert_eq!([fine[0], fine[49]], [0.1, 0.7]);
    assert!(fine.is_sorted(), "{fine:?}");
}
