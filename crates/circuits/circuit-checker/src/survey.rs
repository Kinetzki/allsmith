use std::collections::HashMap;

use allsmith_electronics_model::{Component, PageId, Point, Wire, WireId};
use allsmith_electronics_state::{CircuitState, Net, PageItem};

use crate::{
    drawing::{Drawing, End, Place, Sketch},
    names::Names,
    pins::{Pin, of_components, of_supplies},
};

/// What the rules look at: the net of each pin, what else belongs to that net, and what stands where.
pub struct Survey<'a> {
    pub state: &'a CircuitState,
    /// Those of components in the order of the document, then those of supply symbols.
    pub pins: Vec<Pin<'a>>,
    pub names: Names<'a>,
    pub drawing: Drawing<'a>,
    /// Of each net, in the order of the netlist.
    members: Vec<Members<'a>>,
    net_of_wire: HashMap<WireId, usize>,
}

/// What belongs to a net besides its wires.
#[derive(Default)]
pub struct Members<'a> {
    /// Of components. Of those that lie on each other, only the one that stands for them.
    pub pins: Vec<usize>,
    /// The pins of supply symbols and marks.
    pub supplies: Vec<usize>,
    /// How many pins of components lead here, with all that lie on each other.
    pub count: usize,
    /// How many of them are not among `pins`, because the symbols of their components are missing, or because they are
    /// drawn in several places and belong to another net.
    pub strangers: usize,
    /// Where a name for it is written. None if at most supplies name it.
    pub name: Option<End<'a>>,
    /// Whether one of its pins is left open on purpose.
    pub is_unused: bool,
}

impl Members<'_> {
    pub fn has_no_pins(&self) -> bool {
        self.pins.is_empty() && self.supplies.is_empty() && self.strangers == 0
    }

    fn is_only(&self, pin: usize) -> bool {
        self.pins == [pin] && self.supplies.is_empty() && self.strangers == 0 && self.name.is_none()
    }
}

impl<'a> Survey<'a> {
    pub fn new(state: &'a CircuitState) -> Self {
        let mut sketch = Sketch::default();
        let mut pins = of_components(state, &mut sketch);
        of_supplies(state, &mut sketch, &mut pins);
        for (page, sheet) in state.circuit.pages.iter().enumerate() {
            for label in &sheet.labels {
                sketch.add((page, label.at), End::Label(page, label));
            }
            for wire in &sheet.wires {
                let end = End::Wire(page, wire);
                sketch.add((page, wire.from), end);
                if wire.to != wire.from {
                    sketch.add((page, wire.to), end);
                }
                sketch.add_wire((page, wire.from), wire.to, end);
            }
        }
        let nets = state.netlist.nets().iter().enumerate();
        let mut survey = Self {
            state,
            names: Names::new(state, &pins),
            drawing: sketch.finish(|end| kind(&pins, end)),
            pins,
            members: Vec::new(),
            net_of_wire: nets.flat_map(|(index, net)| net.wires.iter().map(move |wire| (*wire, index))).collect(),
        };
        survey.find_nets_of_supplies();
        survey.members = survey.members();
        survey
    }

    /// One that names a net belongs to it wherever it stands, and a mark to the net of whatever it stands at.
    fn find_nets_of_supplies(&mut self) {
        let first = self.pins.partition_point(|pin| pin.component().is_some());
        for index in first..self.pins.len() {
            self.pins[index].net = self.pins[index].own_net().and_then(|name| self.net_called(name));
        }
        for index in first..self.pins.len() {
            if let Some(place) = self.pins[index].place.filter(|_| self.pins[index].is_mark()) {
                let net = self.around(place).find_map(|end| self.net_of(end));
                self.pins[index].net = net;
            }
        }
    }

    fn members(&self) -> Vec<Members<'a>> {
        let nets = self.state.netlist.nets();
        let mut all: Vec<Members> =
            nets.iter().map(|net| Members { count: net.pins.len(), ..Members::default() }).collect();
        for split in &self.state.netlist.split_pins {
            if let Ok(net) = nets.binary_search_by(|net| net.name.cmp(&split.nets[1])) {
                all[net].count += 1;
            }
        }
        all.iter_mut().for_each(|members| members.strangers = members.count);
        for (index, pin) in self.pins.iter().enumerate() {
            let Some(members) = pin.net.and_then(|net| all.get_mut(net)) else { continue };
            members.is_unused |= pin.is_unused;
            if pin.component().is_none() {
                members.supplies.push(index);
                continue;
            }
            members.strangers = members.strangers.saturating_sub(1);
            if pin.lead == index {
                members.pins.push(index);
            }
        }
        let at_pins = (0..self.pins.len()).map(End::Name);
        let pages = self.state.circuit.pages.iter().enumerate();
        let labels = pages.flat_map(|(page, sheet)| sheet.labels.iter().map(move |label| End::Label(page, label)));
        for end in at_pins.chain(labels) {
            let net = self.name_of(end).and_then(|name| self.net_called(name));
            if let Some(members) = net.and_then(|net| all.get_mut(net)) {
                members.name.get_or_insert(end);
            }
        }
        all
    }

    /// With what belongs to each.
    pub fn nets(&self) -> impl Iterator<Item = (&'a Net, &Members<'a>)> {
        self.state.netlist.nets().iter().zip(&self.members)
    }

    pub fn members_with(&self, pin: &Pin) -> Option<&Members<'a>> {
        self.members.get(pin.net?)
    }

    /// Its index in the netlist, and what belongs to it.
    pub fn net_named(&self, name: &str) -> Option<(usize, &Members<'a>)> {
        let net = self.net_called(name)?;
        Some((net, self.members.get(net)?))
    }

    fn net_called(&self, name: &str) -> Option<usize> {
        self.names.find(name)?.net
    }

    /// None for a wire that leads to no pin and to no name.
    pub fn net_of_wire(&self, wire: &Wire) -> Option<&'a Net> {
        self.net_of_wire.get(&wire.id).map(|net| &self.state.netlist.nets()[*net])
    }

    fn net_of(&self, end: End<'a>) -> Option<usize> {
        match end {
            End::Pin(pin) => self.pins[pin].net,
            End::Wire(_, wire) => self.net_of_wire.get(&wire.id).copied(),
            End::Name(_) | End::Label(..) => self.net_called(self.name_of(end)?),
        }
    }

    /// The net name that this gives to what it touches.
    pub fn name_of(&self, end: End<'a>) -> Option<&'a str> {
        match end {
            End::Pin(pin) => self.pins[pin].own_net(),
            End::Name(pin) => self.pins[pin].written_net(),
            End::Label(_, label) => Some(label.net.as_str()),
            End::Wire(..) => None,
        }
    }

    /// Everything that connects at a place. A pin that must stay open does not.
    pub fn around(&self, place: Place) -> impl Iterator<Item = End<'a>> {
        let connects = |end: &End| !matches!(end, End::Pin(pin) if !self.pins[*pin].drawn.connects());
        self.drawing.at(place).filter(connects).chain(self.drawing.over(place))
    }

    /// Whether nothing is connected with this pin, besides those that it stands for.
    pub fn is_open(&self, index: usize) -> bool {
        let pin = &self.pins[index];
        if pin.component().is_some() {
            return self.members_with(pin).is_none_or(|members| members.is_only(index));
        }
        // It is connected with all others of its name, but nobody draws one that is to touch nothing.
        let is_nothing_new = |end| match end {
            End::Pin(other) => other == index || pin.is_mark() && self.pins[other].is_mark(),
            _ => false,
        };
        pin.place.is_none_or(|place| self.around(place).all(is_nothing_new))
    }

    pub fn item(&self, end: End) -> PageItem {
        match end {
            End::Pin(pin) | End::Name(pin) => self.pins[pin].item(),
            End::Label(_, label) => PageItem::Label(label.id),
            End::Wire(_, wire) => PageItem::Wire(wire.id),
        }
    }

    pub fn place_of(&self, end: End) -> (Option<PageId>, Point) {
        match end {
            End::Pin(pin) | End::Name(pin) => self.place_of_pin(&self.pins[pin]),
            End::Label(page, label) => self.on_page((page, label.at)),
            End::Wire(page, wire) => self.on_page((page, wire.from)),
        }
    }

    /// Where one sees the pin, or at least its component.
    pub fn place_of_pin(&self, pin: &Pin) -> (Option<PageId>, Point) {
        match pin.place {
            Some(place) => self.on_page(place),
            None => pin.component().map_or_else(Default::default, place_of_component),
        }
    }

    pub fn on_page(&self, (page, at): Place) -> (Option<PageId>, Point) {
        (self.state.circuit.pages.get(page).map(|page| page.id), at)
    }
}

/// What a rule may ask for at a place.
fn kind(pins: &[Pin], end: &End) -> (u8, bool) {
    match end {
        End::Pin(pin) if !pins[*pin].drawn.connects() => (4, false),
        End::Pin(pin) => (0, pins[*pin].is_mark()),
        End::Name(_) => (1, false),
        End::Label(..) => (2, false),
        End::Wire(..) => (3, false),
    }
}

/// Where its first unit stands.
pub fn place_of_component(component: &Component) -> (Option<PageId>, Point) {
    component.units.first().map_or_else(Default::default, |place| (Some(place.page), place.at))
}
