use allsmith_electronics_model::Point;
use allsmith_electronics_state::CircuitRule;

use crate::{
    drawing::End,
    findings::{Finding, Findings},
    pins::Pin,
    survey::Survey,
    words,
};

/// 1.27 mm, as in KiCad (A116).
const GRID: i64 = 1_270_000;

/// Ends that lie beside the grid, where it is hard to connect anything with them.
pub fn check(survey: &Survey, findings: &mut Findings) {
    for (page, sheet) in survey.state.circuit.pages.iter().enumerate() {
        for wire in &sheet.wires {
            let Some(at) = [wire.from, wire.to].into_iter().find(|at| is_beside_grid(*at)) else { continue };
            findings.warning(CircuitRule::EndpointOffGrid, || Finding {
                items: vec![survey.item(End::Wire(page, wire))],
                place: survey.on_page((page, at)),
                text: format!("{} ends off the grid of 1.27 mm", words::wire(survey.net_of_wire(wire))),
            });
        }
    }
    // Moving a symbol moves all its pins, so one of them is enough.
    for pins in survey.pins.chunk_by(Pin::is_same_symbol) {
        let mut connecting = pins.iter().filter(|pin| pin.drawn.connects());
        let Some(pin) = connecting.find(|pin| pin.place.is_some_and(|(_, at)| is_beside_grid(at))) else { continue };
        findings.warning(CircuitRule::EndpointOffGrid, || Finding {
            items: vec![pin.item()],
            place: survey.place_of_pin(pin),
            text: format!("{} is off the grid of 1.27 mm", words::pin(pin)),
        });
    }
}

fn is_beside_grid(at: Point) -> bool {
    at.x % GRID != 0 || at.y % GRID != 0
}
