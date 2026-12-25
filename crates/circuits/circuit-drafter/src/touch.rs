//! What can touch each other on a page, and so be connected (A116).

use allsmith_electronics_model::{
    Angle, Bounds, Catalog, Circuit, Component, ComponentId, Frame, Label, LabelId, Length, NetName, Page, PageId, Pin,
    PinUse, Point, Supply, SupplyId, UnitPlace, Wire, WireId,
};

use crate::pins::{in_front_of, unit_of};

/// Something that connects wherever it touches something else.
#[derive(Debug, Clone)]
pub struct Thing {
    pub what: What,
    /// Only a point, unless it is a wire or a pin with a name, which stands at the end of a short wire (D40).
    pub line: Line,
    /// Of the net that it brings with it.
    pub name: Option<NetName>,
    /// From the end of a pin into its symbol, by one step along an axis.
    pub inward: Option<Point>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum What {
    Wire(WireId),
    Label(LabelId),
    /// `pin` counts from 0.
    Supply {
        id: SupplyId,
        pin: usize,
    },
    /// `unit` counts from 1, `pin` counts the pins of the unit from 0.
    Pin {
        component: ComponentId,
        unit: u16,
        pin: usize,
    },
}

/// What has to be drawn anew as a whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Owner {
    Wire(WireId),
    Label(LabelId),
    Supply(SupplyId),
    Component(ComponentId),
}

impl What {
    pub fn owner(self) -> Owner {
        match self {
            Self::Wire(id) => Owner::Wire(id),
            Self::Label(id) => Owner::Label(id),
            Self::Supply { id, .. } => Owner::Supply(id),
            Self::Pin { component, .. } => Owner::Component(component),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    pub from: Point,
    pub to: Point,
}

impl Line {
    pub fn at(point: Point) -> Self {
        Self { from: point, to: point }
    }

    pub fn holds(&self, point: Point) -> bool {
        if !(Bounds { min: self.from, max: self.from }).and(Bounds { min: self.to, max: self.to }).contains(point) {
            return false;
        }
        let (along, to) = (self.to - self.from, point - self.from);
        self.is_straight() || i128::from(along.x) * i128::from(to.y) == i128::from(along.y) * i128::from(to.x)
    }

    /// Whether an end of one lies on the other. A mere crossing connects nothing.
    pub fn touches(&self, other: &Self) -> bool {
        self.holds(other.from) || self.holds(other.to) || other.holds(self.from) || other.holds(self.to)
    }

    /// Where an end of one lies on the other.
    pub fn contacts(&self, other: &Self) -> impl Iterator<Item = Point> + use<> {
        let (this, other) = (*self, *other);
        let own = [this.from, this.to].into_iter().filter(move |end| other.holds(*end));
        own.chain([other.from, other.to].into_iter().filter(move |end| this.holds(*end)))
    }

    /// Where it hangs on another one that it touches. Lines that lie on each other do so in one place only, at an end
    /// of the other one if possible.
    pub fn held_at(&self, other: &Self) -> Option<Point> {
        let is_worse = |point: &Point| (*point != other.from && *point != other.to, *point != self.from);
        self.contacts(other).min_by_key(is_worse)
    }

    /// None if this point is not one of its ends.
    pub fn other_end(&self, end: Point) -> Option<Point> {
        match *self {
            Self { from, to } if from == end => Some(to),
            Self { from, to } if to == end => Some(from),
            _ => None,
        }
    }

    /// Whether it runs along one of the axes.
    pub fn is_straight(&self) -> bool {
        self.from.x == self.to.x || self.from.y == self.to.y
    }
}

pub fn on_page<'a>(circuit: &'a Circuit, catalog: Catalog<'a>, page: &'a Page) -> impl Iterator<Item = Thing> + 'a {
    let wires = page.wires.iter().map(|wire| of_wire(wire));
    let labels = page.labels.iter().map(|label| of_label(label));
    let supplies = page.supplies.iter().flat_map(move |supply| of_supply(supply, catalog));
    let pins = circuit.components.iter().flat_map(move |component| of_component(component, catalog, page.id));
    wires.chain(labels).chain(supplies).chain(pins)
}

/// The pins of the units that stand on this page.
pub fn of_component<'a>(
    component: &'a Component,
    catalog: Catalog<'a>,
    page: PageId,
) -> impl Iterator<Item = Thing> + 'a {
    let places = component.units.iter().filter(move |place| place.page == page);
    places.flat_map(move |place| of_unit(component, catalog, place))
}

pub fn of_wire(wire: &Wire) -> Thing {
    let line = Line { from: wire.from, to: wire.to };
    Thing { what: What::Wire(wire.id), line, name: None, inward: None }
}

pub fn of_label(label: &Label) -> Thing {
    Thing { what: What::Label(label.id), line: Line::at(label.at), name: Some(label.net.clone()), inward: None }
}

pub fn of_supply<'a>(supply: &'a Supply, catalog: Catalog<'a>) -> impl Iterator<Item = Thing> + 'a {
    let symbol = catalog.symbol(supply.symbol).ok();
    let is_naming = symbol.is_some_and(|symbol| symbol.naming_pin().is_some());
    let frame = supply.frame();
    symbol.into_iter().flat_map(|symbol| symbol.pins()).zip(0..).map(move |(pin, index)| Thing {
        what: What::Supply { id: supply.id, pin: index },
        line: Line::at(frame.point(pin.at)),
        name: (is_naming && index == 0).then(|| supply.net.clone()),
        inward: Some(inward(pin, &frame)),
    })
}

/// One that must stay unconnected is no such thing, unless a name stands at it.
fn of_unit<'a>(
    component: &'a Component,
    catalog: Catalog<'a>,
    place: &UnitPlace,
) -> impl Iterator<Item = Thing> + use<'a> {
    let (number, frame) = (place.unit, place.frame());
    let unit = catalog.symbol(component.symbol).ok().and_then(|symbol| unit_of(symbol, number));
    unit.into_iter().flat_map(|unit| unit.pins.iter().zip(0..)).filter_map(move |(pin, index)| {
        let (name, length) = match component.pins.get(&pin.number) {
            Some(PinUse::Net { net, length }) => (Some(net.clone()), *length),
            _ if !pin.connects() => return None,
            _ => (pin.supply_net().map(NetName::new), Length::ZERO),
        };
        let line = Line { from: frame.point(pin.at), to: frame.point(in_front_of(pin, length.nm())) };
        let what = What::Pin { component: component.id, unit: number, pin: index };
        Some(Thing { what, line, name, inward: Some(inward(pin, &frame)) })
    })
}

fn inward(pin: &Pin, frame: &Frame) -> Point {
    let [x, y] = frame.vector(Angle::from(pin.turn).direction());
    Point::nm(x as i64, y as i64)
}
