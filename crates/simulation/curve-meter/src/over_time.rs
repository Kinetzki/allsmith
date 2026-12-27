//! The steps of a simulation are uneven, so every average is weighted by time.

use allsmith_electronics_model::{Quantity, Reading, TimeSpan};
use allsmith_simulation_state::NoValue;

use crate::spot::{EVEN, Spot, cut};

/// A curve that moves less than this, compared with its size, stands still. The rest is rounding.
const STILL: f64 = 1e-6;
/// How far below the middle a curve has to be before it can rise through it again, as a share of its ripple.
const BUMP: f64 = 0.1;

type Point = [f64; 2];

pub fn value(times: &[f64], values: &[f64], reading: &Reading, during: Option<&TimeSpan>) -> Result<f64, NoValue> {
    let [Some(first), Some(last)] = [times.first(), times.last()] else { return Err(NoValue::OutsideTheSimulation) };
    // The simulator does not record the moment of switching on, so the first point stands for what is before it.
    let recorded = |time: Quantity| time.get().max(*first);
    if let Reading::AtTime { time } = reading {
        let spot = Spot::find(times, recorded(*time), EVEN).ok_or(NoValue::OutsideTheSimulation)?;
        return Ok(spot.value(values));
    }
    let part = during.map_or([*first, *last], |part| [recorded(part.from), part.to.map_or(*last, recorded)]);
    let curve = cut(times, values, part, EVEN).ok_or(NoValue::OutsideTheSimulation)?;
    let [lowest, highest] = ends(&curve);
    match reading {
        Reading::Lowest => Ok(lowest),
        Reading::Highest => Ok(highest),
        Reading::Ripple => Ok(highest - lowest),
        Reading::Average => Ok(average(&curve, |a, b| (a + b) / 2.0)),
        // Of a straight line from a to b, squared.
        Reading::Effective => Ok(average(&curve, |a, b| (a * a + a * b + b * b) / 3.0).sqrt()),
        Reading::Frequency => frequency(&curve, [lowest, highest]).ok_or(NoValue::NoPeriod),
        Reading::Reached { level } => reached(&curve, level.get()).ok_or(NoValue::NeverReached),
        Reading::AtRest
        | Reading::AtTime { .. }
        | Reading::Gain { .. }
        | Reading::Angle { .. }
        | Reading::HighestGain
        | Reading::Cutoff { .. } => Err(NoValue::NotRecorded),
    }
}

fn ends(curve: &[Point]) -> [f64; 2] {
    let start = [f64::INFINITY, f64::NEG_INFINITY];
    curve.iter().fold(start, |[lowest, highest], [_, value]| [lowest.min(*value), highest.max(*value)])
}

/// `of_step` gives the average between two points from their values.
fn average(curve: &[Point], of_step: impl Fn(f64, f64) -> f64) -> f64 {
    let whole = curve[curve.len() - 1][0] - curve[0][0];
    if whole == 0.0 {
        return of_step(curve[0][1], curve[0][1]);
    }
    let steps = curve.windows(2).map(|step| (step[1][0] - step[0][0]) * of_step(step[0][1], step[1][1]));
    steps.sum::<f64>() / whole
}

/// From one rise through the middle to the next, on average.
fn frequency(curve: &[Point], [lowest, highest]: [f64; 2]) -> Option<f64> {
    let ripple = highest - lowest;
    if ripple <= STILL * lowest.abs().max(highest.abs()) {
        return None;
    }
    let middle = lowest + ripple / 2.0;
    let mut was_low = false;
    let mut rises = Vec::new();
    for step in curve.windows(2) {
        was_low |= step[0][1] < middle - BUMP * ripple;
        if was_low && step[1][1] >= middle {
            rises.push(crossing(step, middle));
            was_low = false;
        }
    }
    let periods = rises.len().checked_sub(1).filter(|periods| *periods > 0)?;
    Some(periods as f64 / (rises[periods] - rises[0]))
}

fn reached(curve: &[Point], level: f64) -> Option<f64> {
    if curve[0][1] == level {
        return Some(curve[0][0]);
    }
    let is_below = curve[0][1] < level;
    let step = curve.windows(2).find(|step| if is_below { step[1][1] >= level } else { step[1][1] <= level })?;
    Some(crossing(step, level))
}

/// When a step passes this value, which lies between its ends.
fn crossing(step: &[Point], value: f64) -> f64 {
    let [[start, from], [end, to]] = [step[0], step[1]];
    start + (end - start) * (value - from) / (to - from)
}
