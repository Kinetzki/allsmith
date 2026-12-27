//! The way to the state at rest that does not depend on luck: everything is switched on from zero (A353).

use std::fmt::Write;

use allsmith_simulation_state::{Voltages, ZERO};

use crate::{
    Deck,
    calculation::{THROUGH_TIME, less_exact},
    line,
};

/// In seconds. A longer one is for a circuit that is still on its way at the end of the one before.
const TIMES: [f64; 6] = [0.02, 0.2, 2.0, 20.0, 200.0, 2000.0];
const STEPS: f64 = 2000.0;
/// Of the time. Only the rest is recorded.
const SETTLING: f64 = 0.75;

/// In amperes. No net gets twice as much, and each another one, so nothing stays in the balance.
const LEAST_PUSH: f64 = 1e-9;
/// In farads, from each net to 0 V. Without any, a circuit would follow at once, and so stay in the balance after all.
const STRAY_CAPACITANCE: f64 = 1e-13;
/// Of the time: when the push begins, when it fades, and when it is over.
const PUSHED: [f64; 3] = [0.5, 0.6, 0.65];
/// Of the time: the first step after the beginning of the push. With a step that is longer than what a transistor takes
/// to leave the balance, the simulator would keep it there. Not every model can follow so short ones, so the second one
/// is for those. The later steps are longer and longer, for slow circuits.
const FIRST_STEPS: [f64; 2] = [1e-12, 5e-7];
const STEPS_PER_DECADE: f64 = 15.0;
/// Of the time. Behind this, no step is shorter than the simulator's own.
const LAST_STEP: f64 = 3e-3;
/// What the simulator calls the net that the push comes from.
const PUSHING: &str = "push";

/// The circuit of a deck, in which every source has the value that it begins with.
#[derive(Debug, Clone, PartialEq)]
pub struct SwitchedOn {
    pub(crate) circuit: String,
    /// None when no two parts can hold each other in the balance.
    pub(crate) pushed: Option<Pushed>,
    /// Whether the calculation begins there. Otherwise the state at rest is all that was asked for.
    pub is_start: bool,
}

/// Nets by the names that the simulator has for them.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Pushed {
    pub nets: Vec<String>,
    /// The gates without a capacitance, each with its source, and what a real one has there at least, in farads.
    /// Without any, no step would be short enough.
    pub gates: Vec<([String; 2], f64)>,
}

impl SwitchedOn {
    /// For each time, the texts to try until one has a solution. They record everything, also inside models.
    pub fn texts(&self) -> impl Iterator<Item = Vec<String>> {
        TIMES.into_iter().map(|time| {
            let pushes = self.pushed.iter().flat_map(|pushed| FIRST_STEPS.map(|first| pushed.push(time, first)));
            let without = self.text(time, "");
            // Only where it ends counts, so nobody has to know that this one is less exact.
            let last = less_exact(&without).next();
            pushes.map(|push| self.text(time, &push)).chain([without]).chain(last).collect()
        })
    }

    fn text(&self, time: f64, push: &str) -> String {
        let (step, begin) = (time / STEPS, time * SETTLING);
        format!("{}{push}{THROUGH_TIME}\n.tran {step:e} {time:e} {begin:e} {step:e} uic\n.end\n", self.circuit)
    }

    /// Asks the simulator for the state at rest near these voltages. Records everything, too.
    pub fn at_rest_from(&self, voltages: &Voltages) -> String {
        format!("{}{}.op\n.end\n", self.circuit, beginning(voltages))
    }
}

impl Pushed {
    /// Two equal halves can hold each other where no real circuit stays, and the simulator knows no noise (F63). In a
    /// slow circuit, a quick part is pushed as early as in a quick one: later, the steps are too long for it.
    fn push(&self, time: f64, first_step: f64) -> String {
        let mut text = format!("vpush {PUSHING} {ZERO} pwl(0 0");
        for time in TIMES.into_iter().take_while(|earlier| *earlier <= time) {
            let [begin, fading, end] = PUSHED.map(|share| share * time);
            let steps = (0..).map(|step| first_step * 10f64.powf(f64::from(step) / STEPS_PER_DECADE));
            let steps = steps.take_while(|step| *step < LAST_STEP);
            let steps: String = steps.map(|step| format!(" {:e} 1", begin + step * time)).collect();
            write!(text, " {begin:e} 0{steps} {fading:e} 1 {end:e} 0").expect("writing to a text cannot fail");
        }
        line(&mut text, format_args!(")"));
        for (index, net) in self.nets.iter().enumerate() {
            let push = LEAST_PUSH * (1.0 + index as f64 / self.nets.len() as f64);
            line(&mut text, format_args!("gpush{} {ZERO} {net} {PUSHING} {ZERO} {push:e}", index + 1));
            line(&mut text, format_args!("cstray{} {net} {ZERO} {STRAY_CAPACITANCE:e}", index + 1));
        }
        for (index, ([gate, source], least)) in self.gates.iter().enumerate() {
            line(&mut text, format_args!("cgate{} {gate} {source} {least:e}", index + 1));
        }
        text
    }
}

impl Deck {
    /// The same calculation, for which the simulator looks for the state at rest near these voltages.
    pub fn starting_from(&self, voltages: &Voltages) -> String {
        let circuit = self.text.strip_suffix(".end\n").expect("every deck ends like this");
        format!("{circuit}{}.end\n", beginning(voltages))
    }
}

/// The names come back from the simulator, which has some of them from the text of a model.
fn beginning(voltages: &Voltages) -> String {
    let is_plain = |letter: char| letter.is_ascii_alphanumeric() || "_.+-#".contains(letter);
    let mut text = String::new();
    for (name, volts) in voltages.0.iter().filter(|(name, _)| *name != PUSHING && name.chars().all(is_plain)) {
        writeln!(text, ".nodeset v({name})={volts:e}").expect("writing to a text cannot fail");
    }
    text
}
