use std::{collections::BTreeMap, sync::Arc};

use allsmith_electronics_model::{Page, Point, Symbol, SymbolId, WireId};

use crate::{names::Strength, pins::ComponentPin};

/// The page, and the place on it.
pub type Place = (usize, Point);

/// What stands on the pages, as far as it connects.
pub struct Drawing<'a> {
    /// Sorted by place.
    pub ends: Vec<End<'a>>,
    /// Of each page. The short wires with names are among them, so that what a page shows is what is connected.
    pub wires: Vec<Vec<(Point, Point)>>,
}

/// It connects with whatever else ends at its place, and with the wires that lie there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct End<'a> {
    pub place: Place,
    pub what: What<'a>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum What<'a> {
    /// Its index.
    Pin(usize),
    /// The pin of a supply symbol that names nothing, such as PWR_FLAG.
    Mark,
    Name(Strength, &'a str),
    Wire(WireId),
    /// The other end of a wire, or the end at the pin of one that carries a name.
    WireEnd,
}

impl<'a> Drawing<'a> {
    pub fn new(pages: &[&'a Page], symbols: &BTreeMap<SymbolId, Arc<Symbol>>, pins: &[ComponentPin<'a>]) -> Self {
        let mut drawing = Self { ends: Vec::new(), wires: vec![Vec::new(); pages.len()] };
        for (index, pin) in pins.iter().enumerate() {
            match pin.place() {
                Some(place) => drawing.add_pin(index, pin, place),
                None => drawing.add_loose_pin(index, pin),
            }
        }
        for (page, sheet) in pages.iter().enumerate() {
            drawing.add_page(page, sheet, symbols);
        }
        drawing.ends.sort_unstable();
        drawing
    }

    fn add(&mut self, place: Place, what: What<'a>) {
        self.ends.push(End { place, what });
    }

    fn add_pin(&mut self, index: usize, pin: &ComponentPin<'a>, place: Place) {
        if pin.connects() {
            self.add(place, What::Pin(index));
        }
        if let Some(net) = pin.supply_net() {
            self.add(place, What::Name(Strength::HiddenPin, net));
        }
        if let Some((net, length)) = pin.written_net()
            && let Some(end) = pin.outwards(length)
        {
            self.add(place, What::WireEnd);
            self.add(end, What::Name(Strength::Written, net));
            self.wires[place.0].push((place.1, end.1));
        }
    }

    /// Its unit is on no page, so it stands alone, as if on a page of its own. Two names could not be shown to meet
    /// there, so that of a supply pin only counts when no other is written.
    fn add_loose_pin(&mut self, index: usize, pin: &ComponentPin<'a>) {
        let written = pin.written_net().map(|(net, _)| What::Name(Strength::Written, net));
        let name = written.or_else(|| pin.supply_net().map(|net| What::Name(Strength::HiddenPin, net)));
        if pin.connects()
            && let Some(name) = name
        {
            let place = (self.wires.len() + index, Point::ORIGIN);
            self.add(place, What::Pin(index));
            self.add(place, name);
        }
    }

    fn add_page(&mut self, page: usize, sheet: &'a Page, symbols: &BTreeMap<SymbolId, Arc<Symbol>>) {
        for wire in &sheet.wires {
            self.add((page, wire.from), What::Wire(wire.id));
            self.add((page, wire.to), What::WireEnd);
            self.wires[page].push((wire.from, wire.to));
        }
        for label in &sheet.labels {
            self.add((page, label.at), What::Name(Strength::Written, label.net.as_str()));
        }
        for supply in &sheet.supplies {
            let Some(symbol) = symbols.get(&supply.symbol) else { continue };
            let name = symbol.naming_pin().map(|_| What::Name(Strength::SupplySymbol, supply.net.as_str()));
            let whats = name.into_iter().chain(std::iter::repeat(What::Mark));
            for (pin, what) in symbol.pins().zip(whats) {
                self.add((page, supply.frame().point(pin.at)), what);
            }
        }
    }
}
