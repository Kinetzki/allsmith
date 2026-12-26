//! Values over frequency are compared with the input, whose signal has the size 1 and the angle 0.

use allsmith_electronics_model::{Reading, Towards};
use allsmith_simulation_state::NoValue;

use crate::spot::{LOGARITHMIC, Spot};

/// Half the power: 3 dB, as everybody says.
const DROP: f64 = 10.0 * std::f64::consts::LOG10_2;
/// Stands for nothing at all, which has no size in dB. This is -400 dB.
const LEAST: f64 = 1e-20;

pub fn value(frequencies: &[f64], values: &[[f64; 2]], reading: &Reading) -> Result<f64, NoValue> {
    let spot = |frequency: f64| Spot::find(frequencies, frequency, LOGARITHMIC).ok_or(NoValue::OutsideTheSimulation);
    match reading {
        Reading::Gain { frequency } => Ok(spot(frequency.get())?.value(&gains(values))),
        Reading::Angle { frequency } => {
            let spot = spot(frequency.get())?;
            let [start, end] = spot.ends(&angles(values));
            Ok(half_turns(start + half_turns(end - start) * spot.share))
        }
        Reading::HighestGain => Ok(gains(values).into_iter().fold(f64::NEG_INFINITY, f64::max)),
        Reading::Cutoff { towards } => cutoff(frequencies, &gains(values), *towards).ok_or(NoValue::NeverReached),
        Reading::AtRest
        | Reading::AtTime { .. }
        | Reading::Lowest
        | Reading::Highest
        | Reading::Average
        | Reading::Effective
        | Reading::Ripple
        | Reading::Frequency
        | Reading::Reached { .. } => Err(NoValue::NotRecorded),
    }
}

/// In dB.
pub fn gains(values: &[[f64; 2]]) -> Vec<f64> {
    values.iter().map(|[real, imaginary]| 20.0 * real.hypot(*imaginary).max(LEAST).log10()).collect()
}

/// In degrees, from -180 to 180. Below 0 it is behind the input.
pub fn angles(values: &[[f64; 2]]) -> Vec<f64> {
    values.iter().map(|[real, imaginary]| imaginary.atan2(*real).to_degrees()).collect()
}

fn half_turns(angle: f64) -> f64 {
    180.0 - (180.0 - angle).rem_euclid(360.0)
}

fn cutoff(frequencies: &[f64], gains: &[f64], towards: Towards) -> Option<f64> {
    let highest = (0..gains.len()).max_by(|a, b| gains[*a].total_cmp(&gains[*b]))?;
    let wanted = gains[highest] - DROP;
    let is_below = |index: &usize| gains[*index] <= wanted;
    let [before, after] = match towards {
        Towards::HigherFrequencies => (highest..gains.len()).find(is_below).map(|after| [after - 1, after]),
        Towards::LowerFrequencies => (0..highest).rev().find(is_below).map(|after| [after + 1, after]),
    }?;
    let share = (gains[before] - wanted) / (gains[before] - gains[after]);
    let [start, end] = [before, after].map(|index| frequencies[index].log10());
    Some(10f64.powf(start + (end - start) * share))
}
