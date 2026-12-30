//! Short ways to write the steps.

use allsmith_circuit_drafter::{CircuitStep, ItemName, NewComponent, NumberOrder, PinName};
use allsmith_electronics_model::{Caption, Turn};

use super::{At, point};

/// A new component of which nothing but its symbol is given.
pub fn part(symbol: &str) -> NewComponent {
    NewComponent {
        symbol: symbol.parse().expect("the name has a library"),
        reference: None,
        value: None,
        footprint: None,
        unit: 1,
        page: None,
        at: None,
        turn: Turn::None,
        mirrored: false,
    }
}

pub fn add(components: impl IntoIterator<Item = NewComponent>) -> CircuitStep {
    CircuitStep::AddComponents { components: components.into_iter().collect() }
}

pub fn resistors(count: usize) -> CircuitStep {
    add(std::iter::repeat_n(part("Device:R"), count))
}

pub fn connect(net: &str, pins: &[&str]) -> CircuitStep {
    CircuitStep::Connect { net: net.into(), pins: names(pins) }
}

pub fn disconnect(pins: &[&str]) -> CircuitStep {
    CircuitStep::Disconnect { pins: names(pins) }
}

pub fn leave_open(pins: &[&str]) -> CircuitStep {
    CircuitStep::LeaveOpen { pins: names(pins) }
}

fn names(pins: &[&str]) -> Vec<PinName> {
    pins.iter().map(|pin| PinName((*pin).to_owned())).collect()
}

/// Changes nothing about the text of the first unit yet.
pub fn place_text(component: &str, which: Caption) -> CircuitStep {
    let component = component.to_owned();
    CircuitStep::PlaceText { component, unit: 1, which, at: None, turn: None, hidden: None, reset: false }
}

pub fn delete(items: &[&str]) -> CircuitStep {
    CircuitStep::Delete { items: item_names(items) }
}

pub fn move_by(items: &[&str], by: At) -> CircuitStep {
    CircuitStep::Move { items: item_names(items), by: point(by), turn: Turn::None, mirrored: false, around: None }
}

pub fn turn(items: &[&str], turn: Turn, mirrored: bool, around: At) -> CircuitStep {
    turn_and_move(items, turn, mirrored, around, (0, 0))
}

pub fn turn_and_move(items: &[&str], turn: Turn, mirrored: bool, around: At, by: At) -> CircuitStep {
    CircuitStep::Move { items: item_names(items), by: point(by), turn, mirrored, around: Some(point(around)) }
}

/// Without a place, so that the copies find themselves one.
pub fn duplicate(items: &[&str]) -> CircuitStep {
    let items = item_names(items);
    CircuitStep::Duplicate { items, by: None, turn: Turn::None, mirrored: false, around: None, page: None }
}

pub fn renumber(order: NumberOrder, components: Option<&[&str]>) -> CircuitStep {
    let components = components.map(|components| components.iter().map(|&component| component.to_owned()).collect());
    CircuitStep::Renumber { order, components }
}

fn item_names(items: &[&str]) -> Vec<ItemName> {
    items.iter().map(|item| ItemName((*item).to_owned())).collect()
}
