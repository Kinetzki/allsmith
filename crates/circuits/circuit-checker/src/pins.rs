use std::collections::HashMap;

use allsmith_electronics_model::{
    self as model, Component, ComponentId, Frame, Length, PageId, PinKind, PinUse, Point, Supply, Symbol, SymbolUnit,
    Turn,
};
use allsmith_electronics_state::{CircuitState, PageItem};

use crate::drawing::{End, Place, Sketch};

/// A pin of a component or of a supply symbol.
pub struct Pin<'a> {
    pub owner: Owner<'a>,
    /// As its symbol has it.
    pub drawn: &'a model::Pin,
    /// None if its unit stands on no page.
    pub place: Option<Place>,
    /// Its index in the netlist. None for one that nothing connects.
    pub net: Option<usize>,
    /// The index of the pin that stands for all that lie on each other and have the same name. For most, their own.
    pub lead: usize,
    /// Left open on purpose. A lead is, as soon as one of its pins is.
    pub is_unused: bool,
}

#[derive(Clone, Copy)]
pub enum Owner<'a> {
    /// `unit` counts from 1.
    Component { component: &'a Component, unit: u16 },
    /// A mark such as PWR_FLAG names no net.
    Supply { supply: &'a Supply, symbol: &'a Symbol, is_mark: bool },
}

impl<'a> Pin<'a> {
    pub fn kind(&self) -> PinKind {
        self.drawn.kind
    }

    pub fn component(&self) -> Option<&'a Component> {
        match self.owner {
            Owner::Component { component, .. } => Some(component),
            Owner::Supply { .. } => None,
        }
    }

    pub fn is_mark(&self) -> bool {
        matches!(self.owner, Owner::Supply { is_mark: true, .. })
    }

    pub fn is_same_symbol(&self, other: &Self) -> bool {
        match (self.owner, other.owner) {
            (Owner::Component { component, unit }, Owner::Component { component: other, unit: other_unit }) => {
                component.id == other.id && unit == other_unit
            }
            (Owner::Supply { supply, .. }, Owner::Supply { supply: other, .. }) => supply.id == other.id,
            _ => false,
        }
    }

    /// The net name that belongs to the pin (D40).
    pub fn written_net(&self) -> Option<&'a str> {
        match self.component()?.pins.get(&self.drawn.number)? {
            PinUse::Net { net, .. } => Some(net.as_str()),
            PinUse::Unused => None,
        }
    }

    /// The net that a supply symbol names, or a hidden supply pin (A121).
    pub fn own_net(&self) -> Option<&'a str> {
        match self.owner {
            Owner::Component { .. } => self.drawn.supply_net(),
            Owner::Supply { supply, is_mark, .. } => (!is_mark).then_some(supply.net.as_str()),
        }
    }

    pub fn item(&self) -> PageItem {
        match self.owner {
            Owner::Component { component, .. } => {
                PageItem::Pin { component: component.id, number: self.drawn.number.clone() }
            }
            Owner::Supply { supply, .. } => PageItem::Supply(supply.id),
        }
    }
}

/// Those that stand on no page, with their numbers, which count from 1.
pub fn missing_units<'a>(component: &Component, symbol: &'a Symbol) -> impl Iterator<Item = (u16, &'a SymbolUnit)> {
    let is_placed = |number| component.units.iter().any(|place| place.unit == number);
    (1..).zip(&symbol.units).filter(move |(number, _)| !is_placed(*number))
}

/// Without components whose symbol is missing. A number that stands in several units is one pin, and it is where the
/// first of them is on a page.
pub fn of_components<'a>(state: &'a CircuitState, sketch: &mut Sketch<'a>) -> Vec<Pin<'a>> {
    let pages: HashMap<PageId, usize> =
        state.circuit.pages.iter().enumerate().map(|(index, page)| (page.id, index)).collect();
    let nets = nets_of_pins(state);
    let mut pins: Vec<Pin> = Vec::with_capacity(nets.len());
    let mut known = HashMap::new();
    for component in &state.circuit.components {
        let Some(symbol) = state.symbol_of(component) else { continue };
        known.clear();
        let placed = component.units.iter().filter_map(|place| {
            let own = symbol.units.get(usize::from(place.unit).checked_sub(1)?)?;
            Some((place.unit, own, Some((*pages.get(&place.page)?, place.frame()))))
        });
        let missing = missing_units(component, symbol).map(|(unit, own)| (unit, own, None));
        for (unit, own, place) in placed.chain(missing) {
            let first = pins.len();
            for drawn in &own.pins {
                let number = drawn.number.as_str();
                let usage = component.pins.get(number);
                let index = *known.entry(number).or_insert_with(|| {
                    pins.push(Pin {
                        owner: Owner::Component { component, unit },
                        drawn,
                        place: place.map(|(page, frame)| (page, frame.point(drawn.at))),
                        net: nets.get(&(component.id, number)).copied(),
                        lead: pins.len(),
                        is_unused: usage == Some(&PinUse::Unused),
                    });
                    pins.len() - 1
                });
                let Some((page, frame)) = place else { continue };
                let at = (page, frame.point(drawn.at));
                sketch.add(at, End::Pin(index));
                if let Some(PinUse::Net { length, .. }) = usage {
                    let end = frame.point(in_front(drawn, *length));
                    sketch.add((page, end), End::Name(index));
                    sketch.add_wire(at, end, End::Name(index));
                }
            }
            find_leads(&mut pins[first..], first);
        }
    }
    pins
}

pub fn of_supplies<'a>(state: &'a CircuitState, sketch: &mut Sketch<'a>, pins: &mut Vec<Pin<'a>>) {
    for (page, sheet) in state.circuit.pages.iter().enumerate() {
        for supply in &sheet.supplies {
            let Some(symbol) = state.symbols.get(&supply.symbol) else { continue };
            let naming = symbol.naming_pin();
            for drawn in symbol.pins() {
                let is_mark = !naming.is_some_and(|naming| std::ptr::eq(naming, drawn));
                let place = (page, supply.frame().point(drawn.at));
                sketch.add(place, End::Pin(pins.len()));
                pins.push(Pin {
                    owner: Owner::Supply { supply, symbol, is_mark },
                    drawn,
                    place: Some(place),
                    net: None,
                    lead: pins.len(),
                    is_unused: false,
                });
            }
        }
    }
}

fn nets_of_pins(state: &CircuitState) -> HashMap<(ComponentId, &str), usize> {
    let nets = state.netlist.nets().iter().enumerate();
    nets.flat_map(|(index, net)| net.pins.iter().map(move |pin| ((pin.component, &*pin.number), index))).collect()
}

/// The point at this distance in front of the pin, where its short wire ends.
fn in_front(pin: &model::Pin, distance: Length) -> Point {
    Frame::new(pin.at, (pin.turn + Turn::Half).into()).point(Point::nm(distance.nm(), 0))
}

/// Pins of one unit that lie on each other and have the same name are one to the eye, as in KiCad. The first with a
/// kind that says something stands for the others. `first` is the index of the first of these pins.
fn find_leads(pins: &mut [Pin], first: usize) {
    let says_nothing = |pin: &Pin| matches!(pin.kind(), PinKind::Passive | PinKind::Free);
    let key = |pin: &Pin| (says_nothing(pin), pin.kind(), pin.drawn.hidden);
    let mut order: Vec<usize> = (0..pins.len()).filter(|index| pins[*index].place.is_some()).collect();
    order.sort_by(|a, b| {
        let (a, b) = (&pins[*a], &pins[*b]);
        spot(a).cmp(&spot(b)).then_with(|| key(a).cmp(&key(b)))
    });
    let mut leads = Vec::new();
    for together in order.chunk_by(|a, b| spot(&pins[*a]) == spot(&pins[*b])) {
        let mut lead = together[0];
        for index in together {
            if says_nothing(&pins[*index]) {
                lead = together[0];
            } else if pins[*index].kind() != pins[lead].kind() {
                lead = *index;
            }
            leads.push((*index, lead));
        }
    }
    for (index, lead) in leads {
        pins[index].lead = first + lead;
        pins[lead].is_unused |= pins[index].is_unused;
    }
}

/// The same for pins that may be one to the eye.
fn spot<'p>(pin: &'p Pin) -> (Option<Place>, Option<usize>, &'p str) {
    (pin.place, pin.net, &pin.drawn.name)
}
