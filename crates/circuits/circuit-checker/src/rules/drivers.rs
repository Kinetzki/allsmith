use allsmith_electronics_model::PinKind;
use allsmith_electronics_state::CircuitRule;

use crate::{
    findings::{Finding, Findings},
    survey::Survey,
    words,
};

/// Nets with inputs that nothing drives. As soon as one of them is a supply pin or a supply symbol, only a power
/// output or the mark PWR_FLAG does.
pub fn check(survey: &Survey, findings: &mut Findings) {
    for (net, members) in survey.nets() {
        let Some(first) = members.pins.first() else { continue };
        if members.is_unused || members.strangers > 0 || survey.is_open(*first) {
            continue;
        }
        let pins = || members.pins.iter().chain(&members.supplies).map(|index| &survey.pins[*index]);
        let is_supply = pins().any(|pin| pin.kind() == PinKind::PowerInput);
        let is_driven = pins().any(|pin| match pin.kind() {
            PinKind::PowerOutput => true,
            PinKind::Output | PinKind::Bidirectional | PinKind::TriState | PinKind::Passive => !is_supply,
            _ => false,
        });
        if is_driven {
            continue;
        }
        let (rule, driven) = if is_supply {
            (CircuitRule::PowerPinNotDriven, PinKind::PowerInput)
        } else {
            (CircuitRule::PinNotDriven, PinKind::Input)
        };
        let Some(pin) = pins().find(|pin| pin.kind() == driven) else { continue };
        findings.error(rule, || {
            let (pin_text, name) = (words::pin(pin), words::short(net.name.as_str()));
            let text = if is_supply {
                format!("nothing feeds {pin_text}, because the net {name} has no power output and no PWR_FLAG")
            } else {
                format!("nothing drives {pin_text}, because the net {name} has no output")
            };
            Finding { items: vec![pin.item()], place: survey.place_of_pin(pin), text }
        });
    }
}
