use std::sync::Arc;

use allsmith_circuit_drafter::{CircuitStep, ComponentChange, DraftError, NewComponent, WithoutModel};
use allsmith_doc_model::DocError;
use allsmith_electronics_model::{testing::Sample, *};
use serde_json::{Value, json};

use crate::common::*;

/// 5 V at a net or pin.
fn supplied(at: Value) -> TestSetup {
    let supply = json!({ "name": "supply", "plus": at, "gives": { "voltage": { "type": "constant", "value": 5 } } });
    let setup = json!({ "sources": [supply], "calculation": { "type": "at_rest" } });
    serde_json::from_value(setup).expect("this is a test setup")
}

fn save(id: Option<TestSetupId>, name: &str, setup: TestSetup) -> CircuitStep {
    CircuitStep::SetTestSetup { id, name: name.into(), setup }
}

fn simulate(components: &[&str], simulation: WithoutModel) -> CircuitStep {
    let components = components.iter().map(|&component| component.to_owned()).collect();
    CircuitStep::SetSimulation { components, simulation }
}

#[test]
fn a_test_setup_is_added_changed_and_deleted() {
    let mut bench = Bench::new(sample());
    bench.change(&[save(None, "At rest", supplied(json!({ "net": "VIN" })))]);
    let [added] = &bench.circuit().test_setups[..] else { panic!("there is one test setup") };
    let id = added.id;
    assert_eq!((&*added.name, &added.setup, added.shown.len()), ("At rest", &supplied(json!({ "net": "VIN" })), 0));

    // Only the window can choose the curves that it shows.
    let shown = vec![ShownCurve::Net("OUT".into())];
    let circuit = Arc::make_mut(&mut bench.project.circuits[0]);
    Arc::make_mut(&mut circuit.test_setups[0]).shown.clone_from(&shown);
    bench.change(&[save(Some(id), "At VCC", supplied(json!({ "net": "VCC" })))]);
    let expected = SavedSetup { id, name: "At VCC".into(), setup: supplied(json!({ "net": "VCC" })), shown };
    assert_eq!(bench.circuit().test_setups, [Arc::new(expected)]);
    let same = save(Some(id), "At VCC", supplied(json!({ "net": "VCC" })));
    assert_eq!(bench.draft(&[same]), Ok(vec![]), "nothing is left to change");

    bench.change(&[CircuitStep::DeleteTestSetup { id }]);
    assert_eq!(bench.circuit().test_setups, []);
    let missing = || Err(DraftError::Refused(DocError::NotFound { what: "test setup", id: id.to_string() }));
    assert_eq!(bench.draft(&[save(Some(id), "Again", supplied(json!({ "net": "VIN" })))]), missing());
}

#[test]
fn a_test_setup_follows_the_names_of_what_is_new_in_the_same_change() {
    let mut bench = Bench::new(Sample::new().with("R", &["R1"]));
    let rename = ComponentChange { component: "R2".into(), reference: Some("R9".into()), ..ComponentChange::default() };
    let steps = [
        add([NewComponent { reference: Some("R2".into()), ..part("Device:R") }]),
        connect("VIN", &["R2.1"]),
        save(None, "By name", supplied(json!({ "net": "VIN" }))),
        save(None, "By pin", supplied(json!({ "pin": "R2.2" }))),
        CircuitStep::ChangeComponent(rename),
        CircuitStep::RenameNet { from: "VIN".into(), to: "VBUS".into(), joins: false },
    ];
    bench.change(&steps);
    let setups = bench.circuit().test_setups.iter().map(|saved| (&*saved.name, &saved.setup));
    let expected = [("By name", &supplied(json!({ "net": "VBUS" }))), ("By pin", &supplied(json!({ "pin": "R9.2" })))];
    assert_eq!(setups.collect::<Vec<_>>(), expected);
}

#[test]
fn a_wrong_test_setup_names_its_field_in_the_steps() {
    let bench = Bench::new(sample());
    let mut without_name = supplied(json!({ "net": "VIN" }));
    without_name.sources[0].name = String::new();
    let cases = [
        (save(None, " ", supplied(json!({ "net": "VIN" }))), "edits[1].name"),
        (save(None, "At rest", without_name), "edits[1].setup.sources[0].name"),
        (save(None, "At rest", supplied(json!({ "pin": "R1" }))), "edits[1].setup.sources[0].plus"),
    ];
    for (step, expected) in cases {
        let drafted = bench.draft(&[resistors(1), step]);
        let Err(DraftError::Refused(DocError::SetupInvalid { field, .. })) = drafted else {
            panic!("{expected}: {drafted:?}")
        };
        assert_eq!(field, expected);
    }
}

#[test]
fn components_are_left_out_of_simulations_and_taken_back() {
    let mut bench = Bench::new(sample());
    let left_out = Some(ComponentSimulation::LeftOut);
    let new = add([NewComponent { reference: Some("R7".into()), ..part("Device:R") }]);
    bench.change(&[new, simulate(&["R1", "u1", "R7"], WithoutModel::LeftOut)]);
    let of = |bench: &Bench, reference: &str| bench.component(reference).simulation.clone();
    assert_eq!(
        ["R1", "U1", "R7", "R2"].map(|name| of(&bench, name)),
        [left_out.clone(), left_out.clone(), left_out.clone(), None]
    );
    bench.change(&[simulate(&["R1", "R7"], WithoutModel::ByValue)]);
    assert_eq!(["R1", "U1", "R7"].map(|name| of(&bench, name)), [None, left_out, None]);
    assert_eq!(bench.draft(&[simulate(&["R1"], WithoutModel::ByValue)]), Ok(vec![]));
    let unknown = bench.draft(&[simulate(&["R1", "R8"], WithoutModel::LeftOut)]);
    assert!(matches!(unknown, Err(DraftError::Refused(DocError::NotFound { .. }))), "{unknown:?}");
    assert_eq!(
        bench.draft(&[simulate(&[], WithoutModel::LeftOut)]),
        Err(refused("edits[0].components", "must not be empty"))
    );
}
