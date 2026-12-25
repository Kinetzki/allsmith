use std::collections::HashMap;

use allsmith_electronics_state::CircuitRule;

use crate::{
    findings::{Finding, Findings},
    survey::Survey,
    words,
};

/// Pins that are drawn in several places and lead to different nets there, although each is a single pad.
pub fn check(survey: &Survey, findings: &mut Findings) {
    let split_pins = &survey.state.netlist.split_pins;
    if split_pins.is_empty() {
        return;
    }
    let known = survey.pins.iter().filter_map(|pin| Some(((pin.component()?.id, pin.drawn.number.as_str()), pin)));
    let known: HashMap<_, _> = known.collect();
    for split in split_pins {
        let Some(pin) = known.get(&(split.pin.component, split.pin.number.as_str())) else { continue };
        findings.error(CircuitRule::DifferentUnitNet, || {
            let [net, other] = split.nets.each_ref().map(|net| words::short(net.as_str()));
            let pin_text = words::pin(pin);
            Finding {
                items: vec![pin.item()],
                place: (Some(split.page), split.at),
                text: format!("{pin_text} is drawn in several places, which lead to the nets {net} and {other}"),
            }
        });
    }
}
