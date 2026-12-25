use std::collections::{BTreeMap, HashMap};

use allsmith_electronics_model::{ComponentId, NetName, PageId, Point, WireId};

/// Pins that are connected with each other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Net {
    pub name: NetName,
    /// Whether somebody gave it this name. Otherwise it is called after its first pin (A119).
    pub is_named: bool,
    pub pins: Vec<NetPin>,
    pub wires: Vec<WireId>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NetPin {
    pub component: ComponentId,
    pub number: String,
}

/// A place where wires join two names, although a net can have only one (A118).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Meeting {
    /// The name of the net first.
    pub names: [NetName; 2],
    pub page: PageId,
    pub at: Point,
}

/// A pin that is drawn in several places, as the supply pin that every unit of a symbol shows, and is connected to
/// another net at one of them. On the board it is one pad, which can only be in one net.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitPin {
    pub pin: NetPin,
    /// The net it belongs to first.
    pub nets: [NetName; 2],
    pub page: PageId,
    pub at: Point,
}

/// The nets of a circuit.
#[derive(Debug, Clone, Default)]
pub struct Netlist {
    nets: Vec<Net>,
    pub meetings: Vec<Meeting>,
    pub split_pins: Vec<SplitPin>,
    /// Where more than two wires and pins come together, or one ends in the middle of another.
    pub dots: BTreeMap<PageId, Vec<Point>>,
    by_pin: HashMap<ComponentId, BTreeMap<String, usize>>,
}

impl Netlist {
    /// Names must be unique.
    pub fn new(mut nets: Vec<Net>, meetings: Vec<Meeting>, dots: BTreeMap<PageId, Vec<Point>>) -> Self {
        nets.sort_by(|a, b| a.name.cmp(&b.name));
        let mut by_pin: HashMap<ComponentId, BTreeMap<String, usize>> = HashMap::new();
        for (index, net) in nets.iter().enumerate() {
            for pin in &net.pins {
                by_pin.entry(pin.component).or_default().insert(pin.number.clone(), index);
            }
        }
        Self { nets, meetings, split_pins: Vec::new(), dots, by_pin }
    }

    /// Sorted by name.
    pub fn nets(&self) -> &[Net] {
        &self.nets
    }

    pub fn net(&self, name: &NetName) -> Option<&Net> {
        self.nets.binary_search_by(|net| net.name.cmp(name)).ok().map(|index| &self.nets[index])
    }

    /// The net of a pin. One that nothing connects has none.
    pub fn net_at(&self, component: ComponentId, number: &str) -> Option<&Net> {
        self.by_pin.get(&component)?.get(number).map(|index| &self.nets[*index])
    }
}
