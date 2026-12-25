use allsmith_electronics_model::PinKind;
use allsmith_electronics_state::{CircuitRule, Net, Severity};

use crate::{
    findings::{Finding, Findings},
    pins::Pin,
    survey::Survey,
    words,
};

const KINDS: usize = 11;

/// KiCad's table (`ERC_SETTINGS::m_defaultPinMap`), in the order of `PinKind`. A pin that must stay open is on no net.
const TABLE: [[Option<Severity>; KINDS]; KINDS] = {
    const O: Option<Severity> = None;
    const W: Option<Severity> = Some(Severity::Warning);
    const E: Option<Severity> = Some(Severity::Error);
    [
        [O, O, O, O, O, O, W, O, O, O, O],
        [O, E, O, W, O, O, W, O, E, E, E],
        [O, O, O, O, O, O, W, O, W, O, W],
        [O, W, O, O, O, O, W, W, E, W, W],
        [O, O, O, O, O, O, W, O, O, O, O],
        [O, O, O, O, O, O, O, O, O, O, O],
        [W, W, W, W, W, O, W, W, W, W, W],
        [O, O, O, W, O, O, W, O, O, O, O],
        [O, E, W, E, O, O, W, O, E, E, E],
        [O, E, O, W, O, O, W, O, E, O, O],
        [O, E, W, W, O, O, W, O, E, O, O],
    ]
};

/// Which of the pins of a net are named first, as in KiCad: those that are most likely the odd ones.
const ODDEST_FIRST: [PinKind; KINDS] = [
    PinKind::Free,
    PinKind::Unspecified,
    PinKind::Passive,
    PinKind::OpenCollector,
    PinKind::OpenEmitter,
    PinKind::Input,
    PinKind::TriState,
    PinKind::Bidirectional,
    PinKind::Output,
    PinKind::PowerInput,
    PinKind::PowerOutput,
];

fn conflict(a: PinKind, b: PinKind) -> Option<Severity> {
    *TABLE.get(a as usize)?.get(b as usize)?
}

/// Pins that must not be on one net. Listing every pair would bury the mistake, so each pin stands for all its pairs
/// with the pins after it.
pub fn check(survey: &Survey, findings: &mut Findings) {
    for (net, members) in survey.nets() {
        let pins: Vec<&Pin> = members.pins.iter().chain(&members.supplies).map(|index| &survey.pins[*index]).collect();
        check_net(survey, findings, net, pins);
    }
}

fn check_net(survey: &Survey, findings: &mut Findings, net: &Net, mut pins: Vec<&Pin>) {
    // How many of each kind follow, so that no pair has to be looked at.
    let mut following = [0; KINDS];
    let rank = |pin: &Pin| ODDEST_FIRST.iter().position(|kind| *kind == pin.kind());
    pins.iter().filter_map(|pin| rank(pin)).for_each(|rank| following[rank] += 1);
    let worst = |pin: &Pin, following: &[usize; KINDS]| {
        let kinds = ODDEST_FIRST.iter().zip(following).filter(|(_, count)| **count > 0);
        kinds.filter_map(|(kind, _)| conflict(pin.kind(), *kind)).min()
    };
    if pins.len() < 2 || pins.iter().all(|pin| worst(pin, &following).is_none()) {
        return;
    }
    pins.sort_by_key(|pin| rank(pin));
    for (index, pin) in pins.iter().enumerate() {
        let Some(rank) = rank(pin) else { continue };
        following[rank] -= 1;
        let Some(severity) = worst(pin, &following) else { continue };
        findings.add(severity, CircuitRule::PinToPin, || {
            let others = pins[index + 1..].iter().filter(|other| conflict(pin.kind(), other.kind()) == Some(severity));
            let nearest = others.min_by_key(|other| distance(pin, other));
            Finding {
                items: [*pin].into_iter().chain(nearest.copied()).map(Pin::item).collect(),
                place: survey.place_of_pin(pin),
                text: format!(
                    "{} are on the same net {}",
                    nearest.map_or(words::pin(pin), |other| words::pair(pin, other)),
                    words::short(net.name.as_str())
                ),
            }
        });
    }
}

/// Squared, and farther than anything on the same page if they stand on different ones.
fn distance(a: &Pin, b: &Pin) -> i128 {
    match (a.place, b.place) {
        (Some((page, from)), Some((other_page, to))) if page == other_page => {
            let apart = to - from;
            i128::from(apart.x).pow(2) + i128::from(apart.y).pow(2)
        }
        _ => i128::MAX,
    }
}
