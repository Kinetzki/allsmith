use allsmith_electronics_model::PinKind;
use allsmith_electronics_state::CircuitRule;

use crate::{
    drawing::{End, Place},
    findings::{Finding, Findings},
    pins::Pin,
    survey::Survey,
    words,
};

/// Pins that lead nowhere, and pins that do although they must not. One whose unit stands on no page is left to the
/// rule for units.
pub fn check(survey: &Survey, findings: &mut Findings) {
    for (index, pin) in survey.pins.iter().enumerate().filter(|(index, pin)| pin.lead == *index) {
        let Some(place) = pin.place else { continue };
        match pin.kind() {
            PinKind::NotConnected => check_not_connected(survey, findings, (index, pin), place),
            _ if pin.is_unused => check_unused(survey, findings, (index, pin)),
            PinKind::Free => {}
            _ if survey.is_open(index) => findings.error(CircuitRule::PinNotConnected, || Finding {
                items: vec![pin.item()],
                place: survey.on_page(place),
                text: format!("{} is not connected", words::pin(pin)),
            }),
            _ => {}
        }
    }
}

/// KiCad's libraries have pins that must stay open.
fn check_not_connected(survey: &Survey, findings: &mut Findings, (index, pin): (usize, &Pin), place: Place) {
    let written = pin.written_net().map(|_| End::Name(index));
    let Some(other) = written.or_else(|| survey.around(place).next()) else { return };
    findings.warning(CircuitRule::NoConnectConnected, || {
        let mut items = vec![pin.item(), survey.item(other)];
        items.dedup();
        let text = format!("{} must stay open, but {} is connected to it", words::pin(pin), words::end(survey, other));
        Finding { items, place: survey.on_page(place), text }
    });
}

fn check_unused(survey: &Survey, findings: &mut Findings, (index, pin): (usize, &Pin)) {
    let Some(members) = survey.members_with(pin) else { return };
    let other = members.pins.iter().chain(&members.supplies).find(|other| **other != index);
    if other.is_none() && members.strangers == 0 {
        return;
    }
    let other = other.map(|other| &survey.pins[*other]);
    findings.warning(CircuitRule::NoConnectConnected, || Finding {
        items: [pin].into_iter().chain(other).map(Pin::item).collect(),
        place: survey.place_of_pin(pin),
        text: format!(
            "{} is marked as unused, but connected with {}",
            words::pin(pin),
            other.map_or("another pin".to_owned(), words::pin_in_short)
        ),
    });
}
