//! Writes the components, and finds out which nets they hold.

use std::collections::{BTreeMap, BTreeSet};

use allsmith_electronics_model::Passive;
use allsmith_simulation_state::{Names, ZERO};

use crate::{
    HOLDING_RESISTANCE, line,
    measured::Probes,
    models::Models,
    nets::Nets,
    parts::{Kind, Parts, Simulated},
};

/// The simulator knows no resistor without resistance (A304).
const LEAST_RESISTANCE: f64 = 1e-3;

pub struct Writer<'a, 'n> {
    pub text: &'a mut String,
    pub nets: &'a mut Nets<'n>,
    pub probes: &'a Probes,
    /// As `Names` has them.
    pub written: Vec<String>,
    /// Pins of models without a net.
    open: usize,
}

impl<'a, 'n> Writer<'a, 'n> {
    pub fn new(text: &'a mut String, nets: &'a mut Nets<'n>, probes: &'a Probes) -> Self {
        Self { text, nets, probes, written: Vec::new(), open: 0 }
    }

    pub fn write(mut self, parts: &Parts) -> Vec<String> {
        for part in &parts.simulated {
            match &part.kind {
                Kind::Element { kind, value, pins } => self.element(part, *kind, *value, pins),
                Kind::Modelled { model, copies } => self.copies(part, &parts.models, *model, copies),
            }
        }
        self.written
    }

    /// It is left away when nothing can flow through it: a pin is open, or both are in the same net.
    fn element(&mut self, part: &Simulated, kind: Passive, value: f64, pins: &[String; 2]) {
        let pins = pins.each_ref().map(|number| part.pin(number));
        let probes = pins.each_ref().map(|pin| self.probes.at(pin));
        let ends = pins.each_ref().map(|pin| self.nets.net_of(pin));
        let ([Some(from), Some(to)], true) = (ends, ends[0] != ends[1]) else {
            probes.into_iter().flatten().for_each(|probe| self.no_current(probe));
            return;
        };
        let (letter, value) = match kind {
            Passive::Resistor if value == 0.0 => ('r', LEAST_RESISTANCE),
            Passive::Resistor => ('r', value),
            Passive::Capacitor => ('c', value),
            Passive::Inductor => ('l', value),
        };
        if kind != Passive::Capacitor {
            self.nets.connect(from, to);
        }
        let [from, to] = [(from, probes[0]), (to, probes[1])].map(|(net, probe)| self.node(self.nets.name(net), probe));
        line(self.text, format_args!("{} {from} {to} {value:e}", Names::of_component(letter, self.written.len())));
        self.written.push(part.reference.clone());
    }

    /// Those of a double op-amp share the pins of the supply (A334).
    fn copies(&mut self, part: &Simulated, models: &Models, model: usize, copies: &[Vec<Option<String>>]) {
        let numbers: BTreeSet<&String> = copies.iter().flatten().flatten().collect();
        let mut nodes = BTreeMap::new();
        for number in &numbers {
            let pin = part.pin(number);
            if let Some(net) = self.nets.net_of(&pin) {
                nodes.insert(*number, self.node(self.nets.name(net), self.probes.at(&pin)));
            }
        }
        for (pin, probe) in self.probes.of(part.component) {
            if !nodes.contains_key(&pin.number) {
                self.no_current(probe);
            }
        }
        if nodes.is_empty() {
            return;
        }
        for copy in copies {
            let ends: Vec<String> = copy
                .iter()
                .map(|number| number.as_ref().and_then(|number| nodes.get(number).cloned()))
                .map(|node| node.unwrap_or_else(|| self.open_pin()))
                .collect();
            let name = Names::of_component('x', self.written.len());
            line(self.text, format_args!("{name} {} {}", ends.join(" "), Names::of_model(model)));
            self.written.push(part.reference.clone());
            for group in models.conducting(model) {
                let numbers = group.iter().filter_map(|place| copy[*place].as_ref());
                let nets: Vec<_> = numbers.filter_map(|number| self.nets.net_of(&part.pin(number))).collect();
                nets.windows(2).for_each(|pair| self.nets.connect(pair[0], pair[1]));
            }
        }
    }

    /// Where a pin in this net is connected, so that its current is recorded.
    fn node(&mut self, net: String, probe: Option<usize>) -> String {
        let Some(probe) = probe else { return net };
        let pin = Names::of_pin(probe);
        line(self.text, format_args!("{} {net} {pin} dc 0", Names::of_probe(probe)));
        pin
    }

    fn no_current(&mut self, probe: usize) {
        line(self.text, format_args!("{} {} {ZERO} dc 0", Names::of_probe(probe), Names::of_pin(probe)));
    }

    /// Something has to hold it, or the simulator finds no solution.
    fn open_pin(&mut self) -> String {
        self.open += 1;
        let name = format!("open{}", self.open);
        line(self.text, format_args!("r{name} {name} {ZERO} {HOLDING_RESISTANCE:e}"));
        name
    }
}
