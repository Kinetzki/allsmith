use std::{cmp::Ordering, collections::BTreeMap};

use allsmith_electronics_model::{
    Circuit, Component, ComponentId, Frame, Length, Page, Pin, PinUse, Point, SymbolId, Turn, UnitPlace,
};

use crate::parts::{Part, Unit};

/// A pin of a component. Several can have the same number, in different units or side by side.
#[derive(Clone, Copy)]
pub struct ComponentPin<'a> {
    pub component: &'a Component,
    pub number: &'a str,
    /// None for one that only the component knows, because its symbol is missing or has changed (A168).
    pub symbol: Option<(&'a Unit<'a>, &'a Pin)>,
    /// Index of the page, and how the unit stands on it.
    place: Option<(usize, &'a UnitPlace)>,
}

impl<'a> ComponentPin<'a> {
    pub fn connects(&self) -> bool {
        self.symbol.is_none_or(|(_, pin)| pin.connects())
    }

    pub fn supply_net(&self) -> Option<&'a str> {
        self.symbol.and_then(|(_, pin)| pin.supply_net())
    }

    /// The net that is written at the pin, and how long its short wire is (D40).
    pub fn written_net(&self) -> Option<(&'a str, Length)> {
        match self.component.pins.get(self.number) {
            Some(PinUse::Net { net, length }) => Some((net.as_str(), *length)),
            _ => None,
        }
    }

    pub fn is_unused(&self) -> bool {
        self.component.pins.get(self.number) == Some(&PinUse::Unused)
    }

    /// The page and the place on it.
    pub fn place(&self) -> Option<(usize, Point)> {
        self.outwards(Length::ZERO)
    }

    /// The point at this distance in front of the pin, where a wire of this length ends.
    pub fn outwards(&self, distance: Length) -> Option<(usize, Point)> {
        let ((page, place), (_, pin)) = (self.place?, self.symbol?);
        let outwards = Frame::new(pin.at, (pin.turn + Turn::Half).into());
        Some((page, place.frame().point(outwards.point(Point::nm(distance.nm(), 0)))))
    }

    /// The same for all places in which the pin is drawn.
    pub fn key(&self) -> (ComponentId, &'a str) {
        (self.component.id, self.number)
    }

    pub fn is_same_unit(&self, other: &Self) -> bool {
        let unit = |pin: &Self| pin.place.map(|(_, place)| place.unit);
        self.component.id == other.component.id && unit(self) == unit(other)
    }

    /// An order that does not depend on how the document lists its items.
    pub fn order(&self, other: &Self) -> Ordering {
        let key = |pin: &Self| (&pin.component.reference, pin.component.id, pin.number, pin.place());
        key(self).cmp(&key(other))
    }
}

/// `pages` are sorted by id.
pub fn pins_of<'a>(
    circuit: &'a Circuit,
    pages: &[&Page],
    parts: &'a BTreeMap<SymbolId, Part<'a>>,
) -> Vec<ComponentPin<'a>> {
    let mut pins = Vec::new();
    for component in &circuit.components {
        let part = parts.get(&component.symbol);
        for (unit, number) in part.iter().flat_map(|part| &part.units).zip(1..) {
            let place = component.units.iter().find(|place| place.unit == number);
            let page = |place: &UnitPlace| pages.binary_search_by_key(&place.page, |page| page.id).ok();
            let place = place.and_then(|place| Some((page(place)?, place)));
            let symbol = |pin| Some((unit, pin));
            let known =
                unit.pins.iter().map(|pin| ComponentPin { component, number: &pin.number, symbol: symbol(pin), place });
            pins.extend(known);
        }
        let named = component.pins.keys().filter(|number| !part.is_some_and(|part| part.has_pin(number)));
        pins.extend(named.map(|number| ComponentPin { component, number, symbol: None, place: None }));
    }
    pins
}
