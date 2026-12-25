use std::collections::HashSet;

use allsmith_electronics_state::CircuitRule;

use crate::{
    drawing::End,
    findings::{Finding, Findings},
    survey::Survey,
    words,
};

pub fn check(survey: &Survey, findings: &mut Findings) {
    check_labels(survey, findings);
    check_single_pins(survey, findings);
}

/// Names that lead nowhere, and names that join wires which seem only to cross.
fn check_labels(survey: &Survey, findings: &mut Findings) {
    let mut without_pins = HashSet::new();
    for (page, sheet) in survey.state.circuit.pages.iter().enumerate() {
        for label in &sheet.labels {
            let (end, place) = (End::Label(page, label), (page, label.at));
            let finding = |others: &[End], what: &str| Finding {
                items: [end].iter().chain(others).map(|end| survey.item(*end)).collect(),
                place: survey.on_page(place),
                text: format!("{} {what}", words::end(survey, end)),
            };
            if survey.around(place).all(|other| matches!(other, End::Label(..))) {
                findings.error(CircuitRule::LabelDangling, || finding(&[], "is not connected to anything"));
                continue;
            }
            let net = survey.net_named(label.net.as_str());
            if net.is_some_and(|(net, members)| members.has_no_pins() && without_pins.insert(net)) {
                findings.error(CircuitRule::LabelDangling, || finding(&[], "leads to no pin"));
            }
            let crossing: Vec<End> = survey.drawing.over(place).collect();
            if crossing.len() > 1 {
                let what = "stands where wires cross, and connects them";
                findings.warning(CircuitRule::LabelMultipleWires, || finding(&crossing, what));
            }
        }
    }
}

/// Names that connect nothing, because only one pin has them.
fn check_single_pins(survey: &Survey, findings: &mut Findings) {
    for (_, members) in survey.nets() {
        let Some(name) = members.name.filter(|_| !members.is_unused) else { continue };
        let Some(pin) = members.pins.first().or(members.supplies.first()) else { continue };
        if members.count + members.supplies.len() > 1 {
            continue;
        }
        findings.warning(CircuitRule::IsolatedPinLabel, || {
            let pin = &survey.pins[*pin];
            let mut items = vec![survey.item(name), pin.item()];
            items.dedup();
            let text = format!("{} leads only to {}", words::end(survey, name), words::pin(pin));
            Finding { items, place: survey.place_of(name), text }
        });
    }
}
