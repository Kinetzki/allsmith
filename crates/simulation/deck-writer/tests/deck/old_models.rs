//! T-DECK-23: what a result rests on names the components whose model was chosen for another value.

use std::sync::Arc;

use allsmith_deck_writer::write;
use allsmith_electronics_model::{
    Behavior, Component, SimulationModel,
    testing::{Sample, simulating::model_from_file},
};
use allsmith_simulation_state::{OldModel, PartInBasis};

use crate::{
    at_rest,
    models::{from_values, sample, with_model},
    state, with_values,
};

/// Two diodes from `VIN` to `GND` that got this model as a 1N4148.
fn diodes(model: &SimulationModel) -> Sample {
    let sample = sample().with("D", &["D1", "D2"]);
    let sample = sample.connect("VIN", &[("D1", "2"), ("D2", "2")]).connect("GND", &[("D1", "1"), ("D2", "1")]);
    let sample = with_values(sample, &[("D1", "1N4148"), ("D2", "1N4148")]);
    with_model(with_model(sample, "D1", model), "D2", model)
}

fn change_value(sample: &mut Sample, reference: &str, value: &str) {
    let mut changed = Component::clone(sample.circuit.by_reference(reference).unwrap());
    changed.set_value(value.into(), sample.catalog());
    let place = sample.circuit.components.iter().position(|component| component.id == changed.id).unwrap();
    sample.circuit.components[place] = Arc::new(changed);
}

#[test]
fn t_deck_23_a_component_whose_model_was_chosen_for_another_value_is_named_with_both() {
    let model = SimulationModel { name: "Fast one".into(), ..from_values("diode") };
    let mut sample = diodes(&model);
    let before = write(&state(&sample), &at_rest()).unwrap();
    assert_eq!(before.basis.old_models, []);

    change_value(&mut sample, "D2", "SS34");
    let after = write(&state(&sample), &at_rest()).unwrap();
    let expected = OldModel {
        part: PartInBasis { component: sample.id_of("D2"), reference: "D2".into() },
        model: "Fast one".into(),
        for_value: "1N4148".into(),
        value: "SS34".into(),
    };
    assert_eq!(after.basis.old_models, [expected]);
    assert_eq!((after.text, after.basis.models), (before.text, before.basis.models), "it behaves as before");

    Arc::make_mut(&mut sample.circuit.components[1]).fitted = false;
    let without = write(&state(&sample), &at_rest()).unwrap();
    assert_eq!(without.basis.old_models, [], "it takes no part");
}

#[test]
fn t_deck_23_a_model_that_fits_the_new_value_is_not_named() {
    let pins = ["A", "K"];
    let schottky = model_from_file("SS34", &pins, &[".subckt SS34 A K", "r1 A K 1k", ".ends SS34"]);
    let any = model_from_file("Any", &pins, &[".subckt Any A K", "r1 A K 1k", ".ends Any"]);
    let Behavior::File(text) = any.behavior.clone() else { unreachable!() };
    let generic = SimulationModel { behavior: Behavior::Generic(text), ..any };
    for model in [schottky, generic] {
        let mut sample = diodes(&model);
        change_value(&mut sample, "D1", "SS34");
        assert_eq!(write(&state(&sample), &at_rest()).unwrap().basis.old_models, [], "{}", model.name);
    }
}
