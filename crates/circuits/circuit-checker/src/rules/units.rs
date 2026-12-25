use allsmith_electronics_model::PinKind;
use allsmith_electronics_state::{CircuitRule, PageItem, Severity};

use crate::{
    findings::{Finding, Findings},
    pins::missing_units,
    survey::{Survey, place_of_component},
    words,
};

/// A kind of pin and what people call it. None stands for any unit.
type Pins = Option<(PinKind, &'static str)>;

/// Which rule a missing unit breaks, by its pins. The most serious comes first.
const RULES: [(Pins, CircuitRule, Severity); 4] = [
    (Some((PinKind::PowerInput, "power inputs")), CircuitRule::MissingPowerPin, Severity::Error),
    (Some((PinKind::Input, "inputs")), CircuitRule::MissingInputPin, Severity::Warning),
    (Some((PinKind::Bidirectional, "bidirectional pins")), CircuitRule::MissingBidiPin, Severity::Warning),
    (None, CircuitRule::MissingUnit, Severity::Warning),
];

/// Units that stand on no page. Each counts once, by the first rule that it breaks.
pub fn check(survey: &Survey, findings: &mut Findings) {
    for component in &survey.state.circuit.components {
        let Some(symbol) = survey.state.symbol_of(component) else { continue };
        let mut missing: Vec<_> = missing_units(component, symbol).collect();
        for (pins, rule, severity) in RULES {
            let (units, others): (Vec<_>, Vec<_>) = missing
                .into_iter()
                .partition(|(_, unit)| pins.is_none_or(|(kind, _)| unit.pins.iter().any(|pin| pin.kind == kind)));
            missing = others;
            if units.is_empty() {
                continue;
            }
            let units: Vec<u16> = units.into_iter().map(|(number, _)| number).collect();
            findings.add(severity, rule, || {
                let owner = words::component(component);
                let names = words::units(symbol, &units);
                let (has, stands) = if units.len() == 1 { ("has", "stands") } else { ("have", "stand") };
                let text = match pins {
                    _ if component.units.is_empty() => format!("{owner} stands on no page"),
                    Some((_, pins)) => format!("{names} of {owner}, which {has} {pins}, {stands} on no page"),
                    None => format!("{names} of {owner} {stands} on no page"),
                };
                let item = |unit: &u16| PageItem::Unit { component: component.id, unit: *unit };
                Finding { items: units.iter().map(item).collect(), place: place_of_component(component), text }
            });
            if component.units.is_empty() {
                break;
            }
        }
    }
}
