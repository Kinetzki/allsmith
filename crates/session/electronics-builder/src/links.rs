//! What a circuit or a board names although the project lacks it (A168).

use allsmith_doc_model::{DocError, Project};
use allsmith_electronics_model::{
    Board, Circuit, ComponentId, PageId, Point, SupplyId,
    check::{LinkOwner, broken_board_links, broken_circuit_links},
};
use allsmith_electronics_state::{
    BoardItem, BoardProblem, BoardRule, CircuitProblem, CircuitRule, FootprintOwner, PageItem, Severity,
};

pub fn broken_in_circuit(project: &Project, circuit: &Circuit) -> Vec<CircuitProblem> {
    let broken = broken_circuit_links(circuit, project.catalog());
    let problems = broken.into_iter().filter_map(|link| {
        let missing = missing(&link.reason);
        // Without a model a component is still drawn, bought and soldered as before.
        let severity = if missing == "simulation model" { Severity::Warning } else { Severity::Error };
        let (item, page, at, owner) = match link.of {
            LinkOwner::Component(id) => of_component(circuit, id)?,
            LinkOwner::Supply(id) => of_supply(circuit, id)?,
            LinkOwner::Board | LinkOwner::Placement(_) | LinkOwner::Loose(_) => return None,
        };
        Some(CircuitProblem {
            rule: CircuitRule::BrokenLink,
            severity,
            items: vec![item],
            page,
            at,
            text: format!("{owner} uses a {missing} that is not in the project"),
            note: None,
        })
    });
    problems.collect()
}

pub fn broken_on_board(project: &Project, board: &Board, circuit: Option<&Circuit>) -> Vec<BoardProblem> {
    let broken = broken_board_links(board, circuit, project.catalog());
    let problems = broken.into_iter().filter_map(|link| {
        let missing = missing(&link.reason);
        let (items, at, text) = match link.of {
            LinkOwner::Board => {
                (Vec::new(), Point::ORIGIN, format!("the {missing} of the board is not in the project"))
            }
            LinkOwner::Placement(id) => {
                let item = BoardItem::Footprint(FootprintOwner::Component(id));
                let text = "the board has a place for a component that is not in its circuit".to_owned();
                (vec![item], board.placement(id)?.at, text)
            }
            LinkOwner::Loose(id) => {
                let loose = board.loose.iter().find(|loose| loose.id == id)?;
                let text = format!("{} uses a {missing} that is not in the project", name(&loose.reference));
                (vec![BoardItem::Footprint(FootprintOwner::Loose(id))], loose.at, text)
            }
            LinkOwner::Component(_) | LinkOwner::Supply(_) => return None,
        };
        let (rule, severity) = (BoardRule::BrokenLink, Severity::Error);
        Some(BoardProblem { rule, severity, items, at, layer: None, sizes: None, text, note: None })
    });
    problems.collect()
}

type Place = (PageItem, Option<PageId>, Point, String);

/// Where its first unit stands.
fn of_component(circuit: &Circuit, id: ComponentId) -> Option<Place> {
    let component = circuit.component(id)?;
    let place = component.units.first();
    let item = PageItem::Unit { component: id, unit: place.map_or(1, |place| place.unit) };
    let at = place.map_or(Point::ORIGIN, |place| place.at);
    Some((item, place.map(|place| place.page), at, name(&component.reference).to_owned()))
}

fn of_supply(circuit: &Circuit, id: SupplyId) -> Option<Place> {
    circuit.pages.iter().find_map(|page| {
        let supply = page.supplies.iter().find(|supply| supply.id == id)?;
        Some((PageItem::Supply(id), Some(page.id), supply.at, format!("the supply symbol {}", supply.net)))
    })
}

fn missing(reason: &DocError) -> &'static str {
    match reason {
        DocError::NotFound { what, .. } => what,
        _ => "part",
    }
}

fn name(reference: &str) -> &str {
    if reference.is_empty() { "a component" } else { reference }
}
