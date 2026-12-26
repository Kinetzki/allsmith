//! What the simulator is asked to work out.

use allsmith_electronics_model::{Calculation, Start};

use crate::DeckError;

/// Without a wish, the time is cut into this many steps at least (A310).
const USUAL_STEPS: f64 = 1000.0;
const MOST_STEPS: f64 = 2e6;
/// Of a result (A310).
const MOST_BYTES: f64 = 1e9;

/// `nets` counts those whose voltage is recorded.
pub fn line(calculation: &Calculation, nets: usize) -> Result<String, DeckError> {
    match calculation {
        Calculation::AtRest => Ok(".op".into()),
        Calculation::OverTime { duration, start, largest_step } => {
            let duration = duration.get();
            let step = largest_step.map_or(duration / USUAL_STEPS, |step| step.get());
            // The axis is recorded, too, and each number has 8 bytes.
            let most = most_steps(8 * (nets + 1));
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
            // Real and imaginary part.
            let most = most_steps(16 * (nets + 1));
            if decades * f64::from(*points_per_decade) > most {
                let reason = format!("at most {} points per decade fit", (most / decades).floor());
                return Err(DeckError::TooLarge { reason });
            }
            Ok(format!(".ac dec {points_per_decade} {from:e} {to:e}"))
        }
    }
}

fn most_steps(bytes_per_step: usize) -> f64 {
    MOST_STEPS.min(MOST_BYTES / bytes_per_step as f64)
}
