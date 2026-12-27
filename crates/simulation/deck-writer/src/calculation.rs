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

/// With the simulator's usual rule, a voltage can go up and down from step to step for good after a jump, and nobody
/// could tell that from what the circuit does. The stricter control of the steps keeps it from shooting over (F60).
pub const THROUGH_TIME: &str = ".options method=gear trtol=1";
/// In coulombs. Usually a charge may be wrong by a hundredth of the first one (F68).
const COARSER: [&str; 2] = ["chgtol=1e-12", "chgtol=1e-11"];

/// The same calculation over time, less exact each time. After a jump, the charge of a small capacitance can ask for
/// shorter steps than the simulator can make (A438).
pub fn less_exact(text: &str) -> impl Iterator<Item = String> {
    COARSER.into_iter().map(move |accuracy| text.replacen(THROUGH_TIME, &format!("{THROUGH_TIME} {accuracy}"), 1))
}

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
            Ok(format!("{THROUGH_TIME}\n.tran {step:e} {duration:e} 0 {step:e}{start}"))
        }
        Calculation::OverFrequency { from, to, points_per_decade, .. } => {
            let (from, to) = (from.get(), to.get());
            let decades = to.log10() - from.log10();
            let per_decade = f64::from(*points_per_decade);
            let steps = decades * per_decade;
            // Real and imaginary part.
            let most = most_steps(16 * (recorded + 1));
            if steps > most {
                let reason = format!("at most {} points per decade fit", (most / decades).floor());
                return Err(DeckError::TooLarge { reason });
            }
            if to / 10.0 < from {
                // Within a decade the simulator ends with the last whole step, unless the steps are equal and at least
                // two. Compared with its frequency, the first one is the longest.
                let longest = from * (10f64.powf(1.0 / per_decade) - 1.0);
                let steps = ((to - from) / longest).ceil().max(2.0);
                return Ok(format!(".ac lin {} {from:e} {to:e}", steps + 1.0));
            }
            // Otherwise it makes whole steps longer until they end there. With one more they get no longer than asked for.
            let is_whole = (steps - steps.round()).abs() < 1e-9 * steps;
            let points_per_decade = points_per_decade + u16::from(!is_whole);
            Ok(format!(".ac dec {points_per_decade} {from:e} {to:e}"))
        }
    }
}

fn most_steps(bytes_per_step: usize) -> f64 {
    MOST_STEPS.min(MOST_BYTES / bytes_per_step as f64)
}
