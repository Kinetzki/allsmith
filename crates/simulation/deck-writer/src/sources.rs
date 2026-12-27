//! The sources and loads of the test setup (A309).

use std::{collections::BTreeMap, fmt::Write};

use allsmith_doc_checks::{DocError, invalid};
use allsmith_electronics_model::{Calculation, Demand, Quantity, Signal, Supplied, TestSetup};
use allsmith_simulation_state::Names;

use crate::{
    line,
    nets::{NetNumber, Nets},
};

/// Of the pulse, the pause or a step of the simulation, whichever is shortest.
const USUAL_EDGE: f64 = 1e-3;

/// `calculation` need not be the one of the test setup. Constant sources give what `changed` has at their place.
pub fn write(
    text: &mut String,
    setup: &TestSetup,
    changed: &BTreeMap<usize, f64>,
    calculation: &Calculation,
    nets: &mut Nets,
) -> Result<(), DocError> {
    let mut fixed: BTreeMap<[NetNumber; 2], &str> = BTreeMap::new();
    for (index, source) in setup.sources.iter().enumerate() {
        let ends = nets.ends_at(&source.plus, source.minus.as_ref(), &format!("sources[{index}]"))?;
        let [plus, minus] = ends.map(|net| nets.name(net));
        let is_input = matches!(calculation, Calculation::OverFrequency { input, .. } if *input == source.name);
        let small_signal = if is_input { " ac 1" } else { "" };
        let signal = words(source.gives.signal(), changed.get(&index).copied(), calculation);
        let signal = format!("{signal}{small_signal}");
        match (&source.gives, source.inner_resistance) {
            // It flows through the source from the first net to the second.
            (Supplied::Current(_), _) => {
                line(text, format_args!("{} {minus} {plus} {signal}", Names::of_source('i', index)));
                continue;
            }
            (Supplied::Voltage(_), Some(resistance)) => {
                let inner = Names::of_inner_net(index);
                line(text, format_args!("{} {inner} {minus} {signal}", Names::of_source('v', index)));
                line(text, format_args!("r{inner} {inner} {plus} {:e}", resistance.get()));
            }
            (Supplied::Voltage(_), None) => {
                let ends = [ends[0].min(ends[1]), ends[0].max(ends[1])];
                if let Some(other) = fixed.insert(ends, &source.name) {
                    let [a, b] = ends.map(|net| nets.known_as(net));
                    let reason = format!("{other} and {} both give a voltage between {a} and {b}", source.name);
                    return Err(invalid(format!("sources[{index}].plus"), reason));
                }
                line(text, format_args!("{} {plus} {minus} {signal}", Names::of_source('v', index)));
            }
        }
        nets.connect(ends[0], ends[1]);
    }
    for (index, load) in setup.loads.iter().enumerate() {
        let ends = nets.ends_at(&load.plus, load.minus.as_ref(), &format!("loads[{index}]"))?;
        let [plus, minus] = ends.map(|net| nets.name(net));
        match load.draws {
            Demand::Current(current) => {
                line(text, format_args!("{} {plus} {minus} dc {:e}", Names::of_load('i', index), current.get()));
            }
            Demand::Resistance(resistance) => {
                line(text, format_args!("{} {plus} {minus} {:e}", Names::of_load('r', index), resistance.get()));
                nets.connect(ends[0], ends[1]);
            }
        }
    }
    Ok(())
}

/// Of all sources, how long the fastest takes to repeat itself.
pub fn shortest_period(setup: &TestSetup) -> Option<f64> {
    let period = |signal: &Signal| match signal {
        Signal::Sine { frequency, .. } => Some(1.0 / frequency.get()),
        Signal::Pulses { period, .. } => period.map(Quantity::get),
        Signal::Constant { .. } | Signal::Points { .. } => None,
    };
    setup.sources.iter().filter_map(|source| period(source.gives.signal())).min_by(f64::total_cmp)
}

/// At rest and over frequency, a source has the value that it begins with.
fn words(signal: &Signal, changed: Option<f64>, calculation: &Calculation) -> String {
    let first = match signal {
        Signal::Constant { value } => changed.unwrap_or(value.get()),
        Signal::Sine { offset, .. } => offset.get(),
        Signal::Pulses { low, .. } => low.get(),
        Signal::Points { points } => points[0][1].get(),
    };
    let at_first = format!("dc {first:e}");
    let Calculation::OverTime { duration, .. } = calculation else { return at_first };
    let over_time = match signal {
        Signal::Constant { .. } => return at_first,
        Signal::Sine { offset, amplitude, frequency } => {
            format!("sin({:e} {:e} {:e})", offset.get(), amplitude.get(), frequency.get())
        }
        Signal::Pulses { low, high, delay, rise, fall, width, period } => {
            let [low, high, delay] = [low, high, delay].map(|value| value.get());
            let [rise, fall] = edges([*rise, *fall], *width, *period, duration.get());
            let width = width.map(Quantity::get);
            if let (Some(width), Some(period)) = (width, period) {
                let period = period.get();
                format!("pulse({low:e} {high:e} {delay:e} {rise:e} {fall:e} {width:e} {period:e})")
            } else {
                let up = delay + rise;
                let down = width.map(|width| [[up + width, high], [up + width + fall, low]]);
                straight_lines([[delay, low], [up, high]].into_iter().chain(down.into_iter().flatten()))
            }
        }
        Signal::Points { points } => straight_lines(points.iter().map(|point| point.map(Quantity::get))),
    };
    format!("{at_first} {over_time}")
}

fn edges(given: [Option<Quantity>; 2], width: Option<Quantity>, period: Option<Quantity>, duration: f64) -> [f64; 2] {
    let taken: f64 = given.into_iter().chain([width]).flatten().map(Quantity::get).sum();
    let pause = period.map(|period| period.get() - taken);
    let step = duration / crate::calculation::USUAL_STEPS;
    let shortest = [width.map(Quantity::get), pause].into_iter().flatten().fold(step, f64::min);
    given.map(|edge| edge.map_or(shortest * USUAL_EDGE, Quantity::get))
}

/// Before the first point, the simulator goes on with its value only when a point stands at the start.
fn straight_lines(points: impl Iterator<Item = [f64; 2]>) -> String {
    let mut text = String::from("pwl(");
    for (index, [time, value]) in points.enumerate() {
        if index == 0 && time > 0.0 {
            write!(text, "0 {value:e} ").expect("writing to a text cannot fail");
        }
        write!(text, "{time:e} {value:e} ").expect("writing to a text cannot fail");
    }
    text.truncate(text.trim_end().len());
    text.push(')');
    text
}
