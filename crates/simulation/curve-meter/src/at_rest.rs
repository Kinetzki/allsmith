//! Which state at rest counts, when the simulator alone could have found a wrong one (A353).

use std::collections::BTreeMap;

use allsmith_electronics_model::NetName;
use allsmith_simulation_state::{AtRest, Axis, Basis, Curves, Values};

/// Of a voltage that has settled, in the last part of what was recorded.
const MOST_CHANGE: f64 = 1e-3;
const LAST_PART: f64 = 0.2;
/// Between two voltages that are the same state.
const MOST_APART: f64 = 1e-2;
/// In volts. The simulator is not sure of anything smaller.
const LEAST: f64 = 1e-5;
/// In volts, from the lowest to the highest one of a circuit that swings for good.
const LEAST_SWING: f64 = 1e-3;
/// Of the swing in the first half of what was recorded. Even a circuit without losses loses more in the simulator.
const LEAST_KEPT: f64 = 0.99;
/// Through the middle, in each half.
const FEWEST_CROSSINGS: usize = 3;

/// What a circuit does after everything was switched on.
#[derive(Debug, Clone, PartialEq)]
pub enum Settling {
    /// It has come to this state.
    AtRest(Curves),
    /// The voltages of these nets still change.
    OnItsWay(Vec<NetName>),
    /// Those of these nets go up and down for good.
    Swings(Vec<NetName>),
}

/// The curves have only the end of the time in which everything was switched on.
pub fn settling(switched_on: &Curves, basis: &Basis) -> Settling {
    let times = match &switched_on.axis {
        Axis::Time(times) => &times[..],
        Axis::AtRest | Axis::Frequency(_) => &[],
    };
    let those_that = |does: &dyn Fn(&[f64]) -> bool| -> Vec<NetName> {
        let nets = switched_on.nets.iter().filter(|(net, values)| !basis.held.contains(net) && does(real(values)));
        nets.map(|(net, _)| net.clone()).collect()
    };
    let from = |share: f64| match times {
        [first, .., last] => times.partition_point(|time| *time < first + share * (last - first)),
        _ => 0,
    };
    let (middle, last_part) = (from(0.5), from(1.0 - LAST_PART));
    let swinging = those_that(&|volts| swings(volts.split_at(middle)));
    if !swinging.is_empty() {
        return Settling::Swings(swinging);
    }
    let changing = those_that(&|volts| still_changes(&volts[last_part..]));
    if changing.is_empty() { Settling::AtRest(at_its_end(switched_on)) } else { Settling::OnItsWay(changing) }
}

fn still_changes(volts: &[f64]) -> bool {
    let [lowest, highest] = range(volts);
    highest - lowest > allowance(MOST_CHANGE, lowest.abs().max(highest.abs()))
}

/// Several times up and down in both halves, and in the second one as far as in the first.
fn swings((first, second): (&[f64], &[f64])) -> bool {
    let halves = [first, second].map(range);
    let [before, after] = halves.map(|[lowest, highest]| highest - lowest);
    let middle = (halves[0][0].min(halves[1][0]) + halves[0][1].max(halves[1][1])) / 2.0;
    let crossings = |volts: &[f64]| volts.windows(2).filter(|pair| (pair[0] < middle) != (pair[1] < middle)).count();
    let is_steady = after > LEAST_SWING && after >= LEAST_KEPT * before;
    is_steady && [first, second].into_iter().all(|half| crossings(half) >= FEWEST_CROSSINGS)
}

/// The lowest and the highest.
fn range(volts: &[f64]) -> [f64; 2] {
    let lowest = volts.iter().copied().fold(f64::INFINITY, f64::min);
    [lowest, volts.iter().copied().fold(f64::NEG_INFINITY, f64::max)]
}

/// `found` is what the simulator says without switching anything on. None when it has found nothing.
pub fn at_rest(found: Option<Curves>, switched_on: Curves, basis: &Basis) -> (Curves, AtRest) {
    match found {
        None => (switched_on, AtRest::OnlySwitchedOn),
        Some(found) if is_same_state(&found, &switched_on, basis) => (found, AtRest::BothWays),
        Some(_) => (switched_on, AtRest::SwitchedOnInstead),
    }
}

/// Whether all voltages are at most 1 % away from the expected ones.
pub fn is_same_state(state: &Curves, expected: &Curves, basis: &Basis) -> bool {
    expected.nets.iter().filter(|(net, _)| !basis.held.contains(net)).all(|(net, expected)| {
        let ends = [Some(expected), state.nets.get(net)].map(|values| values.and_then(|values| real(values).last()));
        let [Some(expected), Some(found)] = ends else { return false };
        (found - expected).abs() <= allowance(MOST_APART, expected.abs())
    })
}

/// A little more, because 1.01 V are not exactly 1 % away from 1 V in the computer.
fn allowance(share: f64, volts: f64) -> f64 {
    (share * volts).max(LEAST) * (1.0 + 1e-9)
}

fn at_its_end(curves: &Curves) -> Curves {
    fn ends<K: Ord + Clone>(all: &BTreeMap<K, Values>) -> BTreeMap<K, Values> {
        let end = |values: &Values| Values::Real(real(values).last().copied().into_iter().collect());
        all.iter().map(|(name, values)| (name.clone(), end(values))).collect()
    }
    Curves { axis: Axis::AtRest, nets: ends(&curves.nets), currents: ends(&curves.currents) }
}

/// Only a calculation over frequency has others, and that knows no state at rest.
fn real(values: &Values) -> &[f64] {
    match values {
        Values::Real(values) => values,
        Values::Complex(_) => &[],
    }
}
