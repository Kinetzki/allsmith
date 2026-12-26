//! Writes a circuit in the language of the simulator.
//!
//! No text of anybody's gets there: nets and components have other names, and all numbers are written here.

mod calculation;
mod measured;
mod nets;
mod parts;
mod pins;
mod sources;

use std::fmt::Write;

use allsmith_doc_checks::DocError;
use allsmith_electronics_model::{Passive, TestSetup};
use allsmith_electronics_state::CircuitState;
use allsmith_simulation_state::{Asked, Basis, Names, ZERO};
use thiserror::Error;

use crate::{
    measured::Probes,
    nets::{NetNumber, Nets},
    parts::{Element, Parts},
};

/// The simulator knows no resistor without resistance (A304).
const LEAST_RESISTANCE: f64 = 1e-3;
/// Between 0 V and nets that nothing else holds at a voltage (A306).
const HOLDING_RESISTANCE: f64 = 1e9;

#[derive(Debug, Clone, PartialEq)]
pub struct Deck {
    pub text: String,
    pub names: Names,
    pub basis: Basis,
    /// The measurements of the test setup, in their order.
    pub asked: Vec<Asked>,
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum DeckError {
    #[error(transparent)]
    SetupInvalid(#[from] DocError),
    #[error("the circuit has no part that can be simulated")]
    NothingToSimulate,
    /// With what would fit.
    #[error("this would take too many steps: {reason}")]
    TooLarge { reason: String },
}

/// The same circuit and test setup always give the same text, wherever the symbols stand.
pub fn write(state: &CircuitState, setup: &TestSetup) -> Result<Deck, DeckError> {
    setup.check()?;
    let mut nets = Nets::new(state, setup)?;
    let parts = Parts::new(state);
    if parts.elements.is_empty() {
        return Err(DeckError::NothingToSimulate);
    }
    let (asked, probes) = measured::find(state, setup, &nets, &parts)?;
    let recorded = nets.count() + probes.count();
    let calculation = calculation::line(&setup.calculation, recorded, sources::shortest_period(setup))?;

    // The first line is only a title.
    let mut text = String::from("* allsmith\n");
    let mut components = Vec::new();
    for element in &parts.elements {
        if write_element(&mut text, element, components.len(), &mut nets, &probes) {
            components.push(element.reference.clone());
        }
    }
    sources::write(&mut text, setup, &mut nets)?;
    let groups = nets.held();
    for (index, group) in groups.iter().enumerate() {
        line(&mut text, format_args!("rheld{} {} {ZERO} {HOLDING_RESISTANCE:e}", index + 1, nets.name(group[0])));
    }
    for net in nets.all() {
        line(&mut text, format_args!(".save v({})", nets.name(net)));
    }
    for index in 0..probes.count() {
        line(&mut text, format_args!(".save i({})", Names::of_probe(index)));
    }
    line(&mut text, format_args!("{calculation}"));
    text.push_str(".end\n");

    let held = groups.iter().flatten().map(|net| nets.known_as(*net).clone()).collect();
    let zero = nets.known_as(NetNumber::ZERO).clone();
    let basis = Basis { zero, left_out: parts.left_out, held, nothing_to_simulate: parts.nothing_to_simulate };
    let names = Names {
        nets: nets.into_names(),
        components,
        sources: setup.sources.iter().map(|source| source.name.clone()).collect(),
        loads: setup.loads.iter().map(|load| load.name.clone()).collect(),
        pins: probes.into_names(),
    };
    Ok(Deck { text, names, basis, asked })
}

/// False when it is left away, because nothing can flow through it: a pin is open, or both are in the same net.
fn write_element(text: &mut String, element: &Element, index: usize, nets: &mut Nets, probes: &Probes) -> bool {
    let pins = element.pins().map(|(_, pin)| pin);
    let [first, second] = pins.each_ref().map(|pin| probes.at(pin));
    let ends = pins.each_ref().map(|pin| nets.net_of(pin));
    let ([Some(from), Some(to)], true) = (ends, ends[0] != ends[1]) else {
        for probe in [first, second].into_iter().flatten() {
            // It records that no current flows.
            line(text, format_args!("{} {} {ZERO} dc 0", Names::of_probe(probe), Names::of_pin(probe)));
        }
        return false;
    };
    let (letter, value) = match element.kind {
        Passive::Resistor if element.value == 0.0 => ('r', LEAST_RESISTANCE),
        Passive::Resistor => ('r', element.value),
        Passive::Capacitor => ('c', element.value),
        Passive::Inductor => ('l', element.value),
    };
    if element.kind != Passive::Capacitor {
        nets.connect(from, to);
    }
    let [from, to] = [(from, first), (to, second)].map(|(net, probe)| {
        let net = nets.name(net);
        let Some(probe) = probe else { return net };
        let pin = Names::of_pin(probe);
        line(text, format_args!("{} {net} {pin} dc 0", Names::of_probe(probe)));
        pin
    });
    line(text, format_args!("{} {from} {to} {value:e}", Names::of_component(letter, index)));
    true
}

fn line(text: &mut String, words: std::fmt::Arguments) {
    writeln!(text, "{words}").expect("writing to a text cannot fail");
}
