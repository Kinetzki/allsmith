//! Writes a circuit in the language of the simulator.
//!
//! No text of anybody's gets there: nets and components have other names, and all numbers are written here.

mod calculation;
mod nets;
mod parts;

use std::fmt::Write;

use allsmith_doc_checks::DocError;
use allsmith_electronics_model::{Calculation, Passive, Source, Supplied, TestSetup};
use allsmith_electronics_state::CircuitState;
use allsmith_simulation_state::{Basis, Names};
use thiserror::Error;

use crate::{
    nets::{NetNumber, Nets},
    parts::Parts,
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
    let calculation = calculation::line(&setup.calculation, nets.count())?;

    // The first line is only a title.
    let mut text = String::from("* allsmith\n");
    let mut components = Vec::new();
    for element in &parts.elements {
        let Some([from, to]) = nets.ends(element) else { continue };
        let (letter, value) = match element.kind {
            Passive::Resistor if element.value == 0.0 => ('r', LEAST_RESISTANCE),
            Passive::Resistor => ('r', element.value),
            Passive::Capacitor => ('c', element.value),
            Passive::Inductor => ('l', element.value),
        };
        if element.kind != Passive::Capacitor {
            nets.connect(from, to);
        }
        let name = Names::of_component(letter, components.len());
        line(&mut text, format_args!("{name} {} {} {value:e}", nets.name(from), nets.name(to)));
        components.push(element.reference.clone());
    }
    for (index, source) in setup.sources.iter().enumerate() {
        let [plus, minus] = nets.places(&source.plus, source.minus.as_ref(), "sources", index)?;
        nets.connect(plus, minus);
        let signal = if is_input(source, &setup.calculation) { " ac 1" } else { "" };
        let Supplied::ConstantVoltage { volts } = source.gives;
        let name = Names::of_source(index);
        line(&mut text, format_args!("{name} {} {} dc {:e}{signal}", nets.name(plus), nets.name(minus), volts.get()));
    }
    for (index, measurement) in setup.measurements.iter().enumerate() {
        nets.places(&measurement.plus, measurement.minus.as_ref(), "measurements", index)?;
    }
    let groups = nets.held();
    for (index, group) in groups.iter().enumerate() {
        line(&mut text, format_args!("rheld{} {} 0 {HOLDING_RESISTANCE:e}", index + 1, nets.name(group[0])));
    }
    for net in nets.all() {
        line(&mut text, format_args!(".save v({})", nets.name(net)));
    }
    line(&mut text, format_args!("{calculation}"));
    text.push_str(".end\n");

    let held = groups.iter().flatten().map(|net| nets.known_as(*net).clone()).collect();
    let zero = nets.known_as(NetNumber::ZERO).clone();
    let sources = setup.sources.iter().map(|source| source.name.clone()).collect();
    let basis = Basis { zero, left_out: parts.left_out, held, nothing_to_simulate: parts.nothing_to_simulate };
    Ok(Deck { text, names: Names { nets: nets.into_names(), components, sources }, basis })
}

fn is_input(source: &Source, calculation: &Calculation) -> bool {
    matches!(calculation, Calculation::OverFrequency { input, .. } if *input == source.name)
}

fn line(text: &mut String, words: std::fmt::Arguments) {
    writeln!(text, "{words}").expect("writing to a text cannot fail");
}
