//! Writes a circuit in the language of the simulator.
//!
//! No text of anybody's gets there: nets and components have other names, and all numbers are written here.

mod calculation;
mod components;
mod measured;
mod models;
mod nets;
mod parts;
mod pins;
mod sources;
mod switched_on;

use std::fmt::Write;

use allsmith_doc_checks::DocError;
use allsmith_electronics_model::{Calculation, Start, TestSetup};
use allsmith_electronics_state::CircuitState;
use allsmith_simulation_state::{Asked, Basis, Changes, Names, ZERO};
use thiserror::Error;

pub use calculation::less_exact;
pub use parts::{part_values, roles};
pub use switched_on::SwitchedOn;

use crate::{
    nets::{NetNumber, Nets},
    parts::Parts,
    switched_on::Pushed,
};

/// Between 0 V and what nothing else holds at a voltage (A306).
const HOLDING_RESISTANCE: f64 = 1e9;
/// In °C (A315).
const USUAL_TEMPERATURE: f64 = 27.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Deck {
    pub text: String,
    /// None unless the calculation begins at the state at rest, and the simulator alone could be wrong about it (A353).
    pub switched_on: Option<SwitchedOn>,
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
    #[error("the simulation model {model} cannot be used: {reason}")]
    ModelRefused {
        model: String,
        /// Of its text. None when it is about the whole.
        line: Option<usize>,
        statement: String,
        reason: String,
    },
}

/// The same circuit and test setup always give the same text, wherever the symbols stand.
pub fn write(state: &CircuitState, setup: &TestSetup) -> Result<Deck, DeckError> {
    write_changed(state, setup, &Changes::default())
}

/// For one run of several. Only these numbers differ from the text without changes.
pub fn write_changed(state: &CircuitState, setup: &TestSetup, changes: &Changes) -> Result<Deck, DeckError> {
    setup.check()?;
    let mut nets = Nets::new(state, setup)?;
    let parts = Parts::new(state, &changes.components)?;
    if parts.simulated.is_empty() {
        return Err(DeckError::NothingToSimulate);
    }
    let (asked, probes) = measured::find(state, setup, &nets, &parts)?;
    let recorded = nets.count() + probes.count();
    let calculation = calculation::line(&setup.calculation, recorded, sources::shortest_period(setup))?;

    // The first line is only a title.
    let mut circuit = String::from("* allsmith\n");
    parts.models.write(&mut circuit);
    let components = components::Writer::new(&mut circuit, &mut nets, &probes).write(&parts);
    let mut sources = String::new();
    sources::write(&mut sources, setup, &changes.sources, &setup.calculation, &mut nets)?;
    let groups = nets.held();
    let mut held = String::new();
    for (index, group) in groups.iter().enumerate() {
        line(&mut held, format_args!("rheld{} {} {ZERO} {HOLDING_RESISTANCE:e}", index + 1, nets.name(group[0])));
    }
    let temperature = format!(".temp {:e}\n", changes.temperature.unwrap_or(USUAL_TEMPERATURE));
    let amplifying = parts.amplifying();
    // A single stage has only one state, whatever resistors and diodes are around it (F63).
    let switched_on = if amplifying.iter().sum::<usize>() > 1 && begins_at_rest(&setup.calculation) {
        let mut at_rest = String::new();
        sources::write(&mut at_rest, setup, &changes.sources, &Calculation::AtRest, &mut nets)?;
        let pushed = (amplifying.len() > 1).then(|| pushed(&parts, &nets));
        let is_start = setup.calculation != Calculation::AtRest;
        Some(SwitchedOn { circuit: [&*circuit, &at_rest, &held, &temperature].concat(), pushed, is_start })
    } else {
        None
    };
    let mut text = [circuit, sources, held, temperature].concat();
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
    let Parts { left_out, nothing_to_simulate, old_models, models, .. } = parts;
    let basis = Basis { zero, left_out, models: models.into_basis(), held, nothing_to_simulate, old_models };
    let names = Names {
        nets: nets.into_names(),
        components,
        sources: setup.sources.iter().map(|source| source.name.clone()).collect(),
        loads: setup.loads.iter().map(|load| load.name.clone()).collect(),
        pins: probes.into_names(),
    };
    Ok(Deck { text, switched_on, names, basis, asked })
}

fn pushed(parts: &Parts, nets: &Nets) -> Pushed {
    let gates = parts.bare_gates().into_iter().filter_map(|(ends, least)| {
        let [Some(gate), Some(source)] = ends.map(|pin| nets.net_of(&pin)) else { return None };
        (gate != source).then(|| ([gate, source].map(|net| nets.name(net)), least))
    });
    Pushed { nets: nets.all().map(|net| nets.name(net)).collect(), gates: gates.collect() }
}

fn begins_at_rest(calculation: &Calculation) -> bool {
    match calculation {
        Calculation::AtRest | Calculation::OverFrequency { .. } => true,
        Calculation::OverTime { start, .. } => *start == Start::AtRest,
    }
}

fn line(text: &mut String, words: std::fmt::Arguments) {
    writeln!(text, "{words}").expect("writing to a text cannot fail");
}
