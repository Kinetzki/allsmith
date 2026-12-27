use allsmith_electronics_state::{CircuitRule, PageItem};

use crate::{
    findings::{Finding, Findings},
    survey::{Survey, place_of_component},
    words,
};

/// Components that behave in a simulation like the part they were before they got another value (A456).
pub fn check(survey: &Survey, findings: &mut Findings) {
    let state = survey.state;
    for component in &state.circuit.components {
        // A model that the project lacks counts as a missing one.
        let model = component.simulation_model().and_then(|model| state.simulation_models.get(&model));
        let (Some(first), Some(model)) = (component.value_of_model(), model) else { continue };
        findings.warning(CircuitRule::ModelOfOldValue, || {
            let now = match component.value.trim() {
                "" => "no value any more".to_owned(),
                value => format!("the value {}", words::short(value)),
            };
            let (name, model, first) = (words::component(component), words::short(&model.name), words::short(first));
            let unit = component.units.first().map_or(1, |place| place.unit);
            Finding {
                items: vec![PageItem::Unit { component: component.id, unit }],
                place: place_of_component(component),
                text: format!("{name} has {now}, but its simulation model {model} was chosen for {first}"),
            }
        });
    }
}
