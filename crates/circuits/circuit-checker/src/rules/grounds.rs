use allsmith_electronics_model::PinKind;
use allsmith_electronics_state::CircuitRule;

use crate::{
    findings::{Finding, Findings},
    pins::Pin,
    survey::Survey,
    words,
};

/// Supply pins with the name of a ground on another net, although other pins of their symbol are on a ground.
pub fn check(survey: &Survey, findings: &mut Findings) {
    let nets = survey.state.netlist.nets();
    let of_symbol = survey.pins.chunk_by(Pin::is_same_symbol).filter(|pins| pins[0].component().is_some());
    for pins in of_symbol {
        let mut others = Vec::new();
        let mut has_ground = false;
        for pin in pins.iter().filter(|pin| matches!(pin.kind(), PinKind::PowerInput | PinKind::PowerOutput)) {
            let Some(net) = pin.net.and_then(|net| nets.get(net)) else { continue };
            if is_ground(net.name.as_str()) {
                has_ground = true;
            } else if is_ground(&pin.drawn.name) {
                others.push((pin, net));
            }
        }
        for (pin, net) in others.into_iter().filter(|_| has_ground) {
            findings.warning(CircuitRule::GroundPinNotGround, || Finding {
                items: vec![pin.item()],
                place: survey.place_of_pin(pin),
                text: format!(
                    "{} is on the net {}, but the symbol has other pins on a ground net",
                    words::pin(pin),
                    words::short(net.name.as_str())
                ),
            });
        }
    }
}

/// As KiCad tells it (`ERC_TESTER::TestGroundPins`).
fn is_ground(name: &str) -> bool {
    let name = name.to_ascii_uppercase();
    name.contains("GND") || name == "EARTH" || name.starts_with("EARTH_") || name == "VSS" || name == "VSSA"
}
