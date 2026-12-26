//! What the simulator is asked to work out.

use allsmith_electronics_model::{Calculation, Start};

use crate::DeckError;

/// Without a wish, the time is cut into this many steps at least (A310).
pub const USUAL_STEPS: f64 = 1000.0;
/// And each period of a source into this many.
const STEPS_OF_A_PERIOD: f64 = 50.0;
const MOST_STEPS: f64 = 2e6;
/// Of a result (A310).
const MOST_BYTES: f64 = 1e9;

/// `recorded` counts the voltages and currents. `period` is the shortest one of a source.
pub fn line(calculation: &Calculation, recorded: usize, period: Option<f64>) -> Result<String, DeckError> {
    match calculation {
        Calculation::AtRest => Ok(".op".into()),
        Calculation::OverTime { duration, start, largest_step } => {
            let duration = duration.get();
            let usual = period.map_or(f64::INFINITY, |period| period / STEPS_OF_A_PERIOD).min(duration / USUAL_STEPS);
            let step = largest_step.map_or(usual, |step| step.get());
            // The axis is recorded, too, and each number has 8 bytes.
            let most = most_steps(8 * (recorded + 1));
            if duration / step > most {
                let reason = format!(
                    "with steps of {step} s at most {} s can be simulated, and for {duration} s the steps have to be {} s \
                     or longer",
                    step * most,
                    duration / most
                );
                return Err(DeckError::TooLarge { reason });
            }
            let start = match start {
                Start::AtRest => "",
                Start::FromZero => " uic",
            };
            Ok(format!(".tran {step:e} {duration:e} 0 {step:e}{start}"))
        }
        Calculation::OverFrequency { from, to, points_per_decade, .. } => {
            let (from, to) = (from.get(), to.get());
            let decades = to.log10() - from.log10();
            let steps = decades * f64::from(*points_per_decade);
            // Real and imaginary part.
            let most = most_steps(16 * (recorded + 1));
            if steps > most {
                let reason = format!("at most {} points per decade fit", (most / decades).floor());
                return Err(DeckError::TooLarge { reason });
            }
            // The simulator ends with the last whole step, so it may have to go one further to get there.
            let whole = steps.round();
            let is_whole = (steps - whole).abs() < 1e-9 * whole.max(1.0);
            let end = if is_whole { to } else { from * 10f64.powf(steps.ceil() / f64::from(*points_per_decade)) };
            Ok(format!(".ac dec {points_per_decade} {from:e} {end:e}"))
        }
    }
}

fn most_steps(bytes_per_step: usize) -> f64 {
    MOST_STEPS.min(MOST_BYTES / bytes_per_step as f64)
}
