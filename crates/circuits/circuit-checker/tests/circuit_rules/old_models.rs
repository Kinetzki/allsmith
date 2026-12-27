//! T-ERC-07: components whose simulation model was chosen for another value than the one that they have.

use allsmith_electronics_model::{
    testing::{
        Sample,
        simulating::{diode, double_op_amp, model_from_file},
    },
    *,
};
use allsmith_electronics_state::CircuitRule;

use crate::common::*;

const RULE: [CircuitRule; 1] = [CircuitRule::ModelOfOldValue];

/// `D1` and `D2` have this value and the model `1N4148`, which was chosen for the other one.
fn diodes(value: &str, for_value: Option<&str>) -> Sample {
    let mut sample = Sample::new();
    sample.symbols.push(diode().into());
    sample.simulation_models.push(model_from_file("1N4148", &["A", "K"], &["*"]).into());
    let mut sample = sample.with("D", &["D1", "D2"]);
    let model = sample.simulation_models[0].id;
    for reference in ["D1", "D2"] {
        let component = component(&mut sample, reference);
        component.value = value.into();
        let (copies, for_value) = (vec![ModelCopy::new()], for_value.map(str::to_owned));
        component.simulation = Some(ComponentSimulation::Model { model, copies, for_value });
    }
    sample
}

#[test]
fn t_erc_07_a_model_that_was_chosen_for_another_value_is_a_warning() {
    let mut sample = diodes("SS34", Some("1N4148"));
    let model = sample.simulation_models[0].id;
    component(&mut sample, "D2").simulation = Some(ComponentSimulation::given(model, vec![ModelCopy::new()]));
    let expected = "warning: D1 has the value SS34, but its simulation model 1N4148 was chosen for 1N4148";
    assert_eq!(texts(&sample, &RULE), [expected]);
    assert_eq!(places(&sample, &RULE), [(vec!["D1:1".to_owned()], (25_400, 101_600))]);

    let without_value = "D1 has no value any more, but its simulation model 1N4148 was chosen for 1N4148";
    assert_eq!(texts(&diodes(" ", Some("1N4148")), &RULE)[0], format!("warning: {without_value}"));
    let long = texts(&diodes(&"9".repeat(200), Some(&"8".repeat(200))), &RULE).remove(0);
    assert!(long.contains(&format!("{}\u{2026},", "9".repeat(60))) && long.ends_with("8\u{2026}"), "{long}");
}

#[test]
fn t_erc_07_nothing_is_said_about_a_model_that_fits_or_is_missing() {
    assert_eq!(texts(&diodes("SS34", None), &RULE), [""; 0]);
    let mut sample = diodes("SS34", Some("1N4148"));
    sample.simulation_models.clear();
    assert_eq!(texts(&sample, &RULE), [""; 0], "the project does not have it");
}

#[test]
fn t_erc_07_the_warning_leads_to_a_unit_that_stands_on_a_page() {
    let mut sample = diodes("SS34", None);
    sample.symbols.push(double_op_amp().into());
    let model = sample.simulation_models[0].id;
    let mut sample = sample.with("LM358", &["U1"]);
    let amplifier = component(&mut sample, "U1");
    amplifier.units[0].unit = 2;
    let for_value = Some("LM358".into());
    amplifier.simulation = Some(ComponentSimulation::Model { model, copies: vec![ModelCopy::new()], for_value });
    assert_eq!(places(&sample, &RULE), [(vec!["U1:2".to_owned()], (76_200, 101_600))]);
}
