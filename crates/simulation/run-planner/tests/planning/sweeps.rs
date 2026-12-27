use allsmith_doc_checks::DocError;
use allsmith_run_planner::plan;
use allsmith_simulation_state::{AtValue, Changes, Unit};
use serde_json::{Value, json};

use crate::{carried_out, parts, runs, setup};

#[test]
fn t_plan_01_without_a_variation_the_circuit_is_simulated_once_as_it_is_drawn() {
    let setup = setup(Value::Null, &["middle"]);
    assert_eq!(runs(&setup, &parts()), [Changes::default()]);
    assert!(!plan(&setup, &parts()).unwrap().has_variation());
}

#[test]
fn t_plan_02_a_sweep_is_one_run_for_each_value_in_their_order() {
    let parts = parts();
    let component = parts[1].component;
    let resistance = |value: f64| Changes { components: [(component, value)].into(), ..Changes::default() };
    let volts = |value: f64| Changes { sources: [(1, value)].into(), ..Changes::default() };
    let sweep = |of: Value, values: Value| json!({ "type": "sweep", "of": of, "values": values });
    let (r2, supply) = (json!({ "component": "r2" }), json!({ "source": "supply" }));
    for (variation, expected) in [
        (sweep(r2.clone(), json!({ "list": [4700, 1000, 0] })), [4700.0, 1000.0, 0.0].map(resistance).to_vec()),
        (sweep(r2, json!({ "list": [22] })), vec![resistance(22.0)]),
        (
            sweep(supply, json!({ "range": { "from": 5, "to": -5, "count": 5 } })),
            [5.0, 2.5, 0.0, -2.5, -5.0].map(volts).to_vec(),
        ),
    ] {
        assert_eq!(runs(&setup(variation, &[]), &parts), expected);
    }
}

#[test]
fn t_plan_02_a_sweep_shows_what_each_value_has_led_to() {
    let variation = json!({ "type": "sweep", "of": { "component": "C1" }, "values": { "list": [1e-9, 1e-6] } });
    let plan = plan(&setup(variation, &["middle", "peak"]), &parts()).unwrap();
    let (runs, measured) = carried_out(&plan, |changes| {
        let value = *changes.components.values().next().unwrap();
        vec![Some(value * 2.0), (value > 1e-8).then_some(7.0)]
    });
    let shown = plan.varied(&measured);
    let at = |run, value, second| AtValue { run, value, measured: vec![Some(value * 2.0), second] };
    assert_eq!((shown.name.as_deref(), shown.unit), (Some("C1"), Some(Unit::Farads)));
    assert_eq!(shown.values, [at(1, 1e-9, None), at(2, 1e-6, Some(7.0))]);
    let [changed] = &plan.changed(&runs[1])[..] else { panic!("one value is different") };
    assert_eq!((&*changed.name, changed.value, changed.unit), ("C1", 1e-6, Unit::Farads));
}

#[test]
fn t_plan_03_temperatures_are_one_run_each() {
    let warm = |temperature: f64| Changes { temperature: Some(temperature), ..Changes::default() };
    let variation = json!({ "type": "temperatures", "values": { "list": [-55, 27, 175] } });
    let setup = setup(variation, &["middle"]);
    let runs = runs(&setup, &parts());
    assert_eq!(runs, [-55.0, 27.0, 175.0].map(warm));
    let plan = plan(&setup, &parts()).unwrap();
    let shown = plan.varied(&[vec![Some(1.0)]]);
    assert_eq!((shown.name.as_deref(), shown.unit), (Some("temperature"), Some(Unit::Celsius)));
    let [changed] = &plan.changed(&runs[2])[..] else { panic!("one value is different") };
    assert_eq!((&*changed.name, changed.value, changed.unit), ("temperature", 175.0, Unit::Celsius));
}

#[test]
fn a_sweep_of_something_without_a_value_is_refused_with_its_field() {
    let refused = |of: Value, values: Value| {
        let variation = json!({ "type": "sweep", "of": of, "values": { "list": values } });
        match plan(&setup(variation, &[]), &parts()) {
            Err(DocError::InvalidArgs { field, reason }) => (field, reason),
            other => panic!("{other:?}"),
        }
    };
    let (field, reason) = refused(json!({ "component": "U1" }), json!([1]));
    assert_eq!(field, "variation.of.component");
    assert!(reason.starts_with("U1 is no resistor"), "{reason}");
    assert_eq!(refused(json!({ "component": "C1" }), json!([1e-6, 0])).0, "variation.values");
    assert_eq!(refused(json!({ "component": "R1" }), json!([1, -1])).0, "variation.values");
    assert_eq!(refused(json!({ "source": "wave" }), json!([1])).0, "variation.of.source", "it is not constant");
}
