//! T-ELEC-29: a component remembers for which value it got its simulation model, once it has another one.

use std::sync::Arc;

use allsmith_doc_checks::{DocError, MAX_TEXT_CHARS};
use allsmith_electronics_model::{
    apply::edited_circuit,
    testing::{
        Sample,
        simulating::{diode, model_from_file, models_from_values},
    },
    *,
};
use serde_json::json;

/// `D1`, for which the project has this model.
fn with_diode(model: SimulationModel) -> Sample {
    let mut sample = Sample::new();
    sample.symbols.push(diode().into());
    sample.simulation_models.push(model.into());
    sample.with("D", &["D1"])
}

fn from_file(name: &str) -> SimulationModel {
    model_from_file(name, &["A", "K"], &["*"])
}

fn from_values(name: &str) -> SimulationModel {
    let diode = models_from_values().into_iter().find(|model| model.name == "diode").unwrap();
    SimulationModel { name: name.into(), ..diode }
}

/// It holds for any diode.
fn generic(name: &str) -> SimulationModel {
    let model = from_file(name);
    let Behavior::File(text) = model.behavior else { unreachable!() };
    SimulationModel { behavior: Behavior::Generic(text), ..model }
}

fn model_of(sample: &Sample) -> ComponentSimulation {
    let model = &sample.simulation_models[0];
    ComponentSimulation::given(model.id, matching_pins(model, sample.symbol("D")).unwrap())
}

fn d1(sample: &Sample) -> &Arc<Component> {
    sample.circuit.by_reference("D1").unwrap()
}

fn edit(sample: &mut Sample, edit: CircuitEdit) {
    sample.circuit = edited_circuit(&sample.circuit, sample.catalog(), &[edit]).unwrap();
}

fn set_value(sample: &mut Sample, value: &str) {
    let details = Details { value: value.into(), ..d1(sample).details() };
    let component = d1(sample).id;
    edit(sample, CircuitEdit::SetDetails { component, details });
}

fn give(sample: &mut Sample, simulation: Option<ComponentSimulation>) {
    let components = vec![d1(sample).id];
    edit(sample, CircuitEdit::SetSimulation { components, simulation });
}

#[test]
fn t_elec_29_a_component_that_gets_another_value_keeps_its_model_and_remembers_the_old_one() {
    let nothing = None;
    for (model, values, expected, what) in [
        (from_file("1N4148"), &["1N4148", "SS34"][..], Some("1N4148"), "another part"),
        (from_file("1N4148"), &["1N4148", "SS34", "BAT54"], Some("1N4148"), "two changes in a row"),
        (from_file("1N4148"), &["1N4148", "SS34", "1N4148"], nothing, "the old value comes back"),
        (from_file("1N4148"), &["1N4148", "SS34", "BAT54", " 1N4148 "], nothing, "it comes back later"),
        (from_file("1N4148"), &["1N4148", ""], Some("1N4148"), "no value any more"),
        (from_file("1N4148"), &["1N4148", "", "SS34"], Some("1N4148"), "another part after that"),
        (from_file("1N4148"), &["", "SS34"], nothing, "there was no other part before"),
        (from_file("1N4148"), &["D", "1n4148"], nothing, "the model is called like the new value"),
        (from_file("1N4148"), &["D", "SS34", "1N4148"], nothing, "it is called like the last value"),
        (from_file("1N4148"), &["D", "1N4148", "SS34"], Some("1N4148"), "it was called like the value before"),
        (from_values("Fast one"), &["BAT54", "bat54"], nothing, "the same part"),
        (from_values("Fast one"), &["BAT54", "SS34", "bat54"], nothing, "the same part comes back"),
        (from_file("1N4148"), &["1N4148", "1n4148"], nothing, "the model is called like both"),
        (from_values("Fast one"), &["4k7", "4K7"], nothing, "the same size"),
        (from_values("Fast one"), &["100 ohm", "100 OHM"], nothing, "a size that can only be read in one of them"),
        (from_values("Fast one"), &["1m", "1M"], Some("1m"), "a thousandth is no million"),
        (from_values("1m"), &["1m", "1M"], Some("1m"), "not even if the model is called so"),
        (from_values("1m"), &["1m", "2m", "1M"], Some("1m"), "nor after a detour"),
        (generic("D"), &["1N4148", "SS34"], nothing, "a generic model holds for any part of its kind"),
    ] {
        let mut sample = with_diode(model);
        let [first, others @ ..] = values else { panic!("no value") };
        set_value(&mut sample, first);
        let given = model_of(&sample);
        give(&mut sample, Some(given));
        others.iter().for_each(|value| set_value(&mut sample, value));
        let component = d1(&sample);
        assert_eq!(component.simulation_model(), Some(sample.simulation_models[0].id), "{what}: the model stays");
        assert_eq!(component.value_of_model(), expected, "{what}");
    }
}

#[test]
fn t_elec_29_a_model_that_is_given_belongs_to_the_value_of_that_moment() {
    let mut sample = with_diode(from_file("1N4148"));
    let given = Some(model_of(&sample));
    set_value(&mut sample, "1N4148");
    give(&mut sample, given.clone());
    set_value(&mut sample, "SS34");
    let marked = d1(&sample).simulation.clone();
    assert_ne!(marked, given);

    let details = Details { reference: "D7".into(), ..d1(&sample).details() };
    let mut renamed = sample.clone();
    edit(&mut renamed, CircuitEdit::SetDetails { component: d1(&sample).id, details });
    assert_eq!(renamed.circuit.by_reference("D7").unwrap().value_of_model(), Some("1N4148"), "only its name differs");

    for (what, simulation, expected) in [
        ("the same model", given.clone(), given.clone()),
        ("the same model with what it remembers", marked, given),
        ("left out", Some(ComponentSimulation::LeftOut), Some(ComponentSimulation::LeftOut)),
        ("by its value", None, None),
    ] {
        let mut sample = sample.clone();
        give(&mut sample, simulation);
        assert_eq!(d1(&sample).simulation, expected, "{what}");
    }

    let given = model_of(&sample);
    give(&mut sample, Some(given));
    set_value(&mut sample, "BAT54");
    assert_eq!(d1(&sample).value_of_model(), Some("SS34"));
}

#[test]
fn t_elec_29_a_file_only_says_it_where_it_matters_and_one_from_before_is_not_doubted() {
    let mut sample = with_diode(from_file("1N4148"));
    let given = model_of(&sample);
    let before = json!({
        "type": "model",
        "model": sample.simulation_models[0].id,
        "copies": [{ "A": "2", "K": "1" }],
    });
    assert_eq!(serde_json::to_value(&given).unwrap(), before);
    assert_eq!(serde_json::from_value::<ComponentSimulation>(before.clone()).unwrap(), given);

    set_value(&mut sample, "1N4148");
    give(&mut sample, Some(given));
    set_value(&mut sample, "SS34");
    let marked = d1(&sample).simulation.clone().unwrap();
    let mut expected = before;
    expected["for_value"] = json!("1N4148");
    assert_eq!(serde_json::to_value(&marked).unwrap(), expected);
    assert_eq!(serde_json::from_value::<ComponentSimulation>(expected).unwrap(), marked);
}

#[test]
fn t_elec_29_a_component_that_is_added_brings_along_what_it_remembers() {
    let sample = with_diode(from_file("1N4148"));
    let added = |for_value: &str| -> Result<Option<String>, DocError> {
        let ComponentSimulation::Model { model, copies, .. } = model_of(&sample) else { unreachable!() };
        let simulation = Some(ComponentSimulation::Model { model, copies, for_value: Some(for_value.into()) });
        let component = Component { simulation, ..sample.component("D", "D2") };
        let circuit = edited_circuit(&sample.circuit, sample.catalog(), &[CircuitEdit::AddComponent { component }])?;
        Ok(circuit.by_reference("D2").unwrap().value_of_model().map(str::to_owned))
    };
    assert_eq!(added("1N4148"), Ok(Some("1N4148".into())));
    match added(&"9".repeat(MAX_TEXT_CHARS + 1)) {
        Err(DocError::InvalidArgs { field, .. }) => assert_eq!(field, "edits[0].component.simulation.for_value"),
        other => panic!("{other:?}"),
    }
}
