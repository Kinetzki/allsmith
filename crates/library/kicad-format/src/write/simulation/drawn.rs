//! Sources that stand in the circuit as components. What they give is in the test setups, at their pins (A410).

use std::sync::Arc;

use allsmith_electronics_model::{
    Calculation, Component, Place, Quantity, SavedSetup, Signal, Source, Supplied, Swept, Symbol, TestSetup, Variation,
};

use super::{Said, check_numbers, fields};
use crate::simulation::{NEVER, loss, numbers_of_pins, written_number};

/// Of the pulse, the pause or a step of the simulation, whichever is shortest, as in our own simulations.
const USUAL_EDGE: f64 = 1e-3;
const USUAL_STEPS: f64 = 1000.0;
/// When nothing says how long anything takes, in seconds.
const SHORT: f64 = 1e-9;

/// A source in a test setup.
struct Placed<'s> {
    setup: &'s TestSetup,
    source: &'s Source,
    /// The numbers of its pins.
    plus: &'s str,
    minus: &'s str,
}

/// None when no test setup has the component as a source.
pub fn source(component: &Component, symbol: &Symbol, setups: &[Arc<SavedSetup>]) -> Option<Said> {
    let numbers = numbers_of_pins(symbol);
    let name = component.reference.as_str();
    let placed = setups.iter().filter_map(|saved| {
        let source = saved.setup.sources.iter().find(|source| source.name == name)?;
        let number = |place| number(place, name).filter(|number| numbers.contains(number));
        Some(Placed {
            setup: &saved.setup,
            source,
            plus: number(&source.plus)?,
            minus: number(source.minus.as_ref()?)?,
        })
    });
    let placed: Vec<Placed<'_>> = placed.collect();
    // Where its value changes from one calculation to the next, it is not the one that the source has otherwise.
    let is_as_usual = |placed: &&Placed<'_>| match &placed.setup.variation {
        Some(Variation::Sweep { of: Swept::Source(swept), .. }) => swept != name,
        _ => true,
    };
    let Placed { setup, source, plus, minus } = placed.iter().find(is_as_usual).or(placed.first())?;
    if let Err(reason) = check_numbers(&[plus, minus]) {
        return Some(Said { is_left_out: true, lost: vec![loss(&reason)], ..Said::default() });
    }
    // The current of KiCad's sources flows into the pin that it calls `+`.
    let (device, first, second) = match source.gives {
        Supplied::Voltage(_) => ("V", plus, minus),
        Supplied::Current(_) => ("I", minus, plus),
    };
    let is_input = |placed: &Placed<'_>| match &placed.setup.calculation {
        Calculation::OverFrequency { input, .. } => input == name,
        _ => false,
    };
    let (kind, mut params) = words(source.gives.signal(), duration(setup));
    if placed.iter().any(is_input) {
        params.push_str(" ac=1");
    }
    let pins = format!("{first}=+ {second}=-");
    let fields = fields(&[("Sim.Device", device), ("Sim.Type", kind), ("Sim.Pins", &pins), ("Sim.Params", &params)]);
    let lost = source.inner_resistance.map(|_| "inner resistances of sources".to_owned());
    Some(Said { fields, is_left_out: false, lost: lost.into_iter().collect() })
}

/// Of a pin of the component with this name.
fn number<'p>(place: &'p Place, name: &str) -> Option<&'p str> {
    match place {
        Place::Pin(pin) => pin.strip_prefix(name)?.strip_prefix('.'),
        Place::Net(_) => None,
    }
}

fn duration(setup: &TestSetup) -> Option<f64> {
    match setup.calculation {
        Calculation::OverTime { duration, .. } => Some(duration.get()),
        _ => None,
    }
}

/// What KiCad calls the signal, and its numbers.
fn words(signal: &Signal, duration: Option<f64>) -> (&'static str, String) {
    let all = |pairs: &[(&str, f64)]| {
        let pairs = pairs.iter().map(|(name, value)| format!("{name}={}", written_number(*value)));
        pairs.collect::<Vec<_>>().join(" ")
    };
    match signal {
        Signal::Constant { value } => ("DC", all(&[("dc", value.get())])),
        Signal::Sine { offset, amplitude, frequency } => {
            ("SIN", all(&[("dc", offset.get()), ("ampl", amplitude.get()), ("f", frequency.get())]))
        }
        Signal::Pulses { low, high, delay, rise, fall, width, period } => {
            let [width, period] = [width, period].map(|time| time.map(Quantity::get));
            let [rise, fall] = edges([*rise, *fall], width, period, duration);
            let [low, high, delay] = [low, high, delay].map(|value| value.get());
            // KiCad cares for the simulator doing only one pulse when nothing stands behind its width.
            let mut pairs = vec![("y1", low), ("y2", high), ("td", delay), ("tr", rise), ("tf", fall)];
            pairs.push(("tw", width.unwrap_or(NEVER)));
            pairs.extend(period.map(|period| ("per", period)));
            ("PULSE", all(&pairs))
        }
        Signal::Points { points } => {
            let mut numbers: Vec<String> = points.iter().flatten().map(|number| written_number(number.get())).collect();
            // The simulator holds the first value only when a point stands at the start.
            if points.first().is_some_and(|[time, _]| *time > Quantity::ZERO) {
                let first = numbers[1].clone();
                numbers.splice(..0, ["0".to_owned(), first]);
            }
            ("PWL", format!("pwl=\"{}\"", numbers.join(" ")))
        }
    }
}

fn edges(given: [Option<Quantity>; 2], width: Option<f64>, period: Option<f64>, duration: Option<f64>) -> [f64; 2] {
    let given = given.map(|edge| edge.map(Quantity::get));
    let taken: f64 = given.into_iter().chain([width]).flatten().sum();
    let pause = period.map(|period| period - taken);
    let step = duration.map(|duration| duration / USUAL_STEPS);
    let shortest = [width, pause, step].into_iter().flatten().reduce(f64::min);
    let usual = shortest.map_or(SHORT, |shortest| shortest * USUAL_EDGE);
    given.map(|edge| edge.unwrap_or(usual))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn written(signal: Value, duration: Option<f64>) -> (&'static str, String) {
        words(&serde_json::from_value(signal).expect("this is a signal"), duration)
    }

    #[test]
    fn t_kicad_23_signals_become_those_of_kicad() {
        let pulses = json!({ "type": "pulses", "high": 5, "width": 1e-6, "period": 3e-6 });
        let slow = json!({ "type": "pulses", "high": 5, "width": 1, "period": 3 });
        let step = json!({ "type": "pulses", "low": -1, "high": 5, "delay": 1e-3 });
        let single = json!({ "type": "pulses", "high": 5, "rise": 1e-9, "fall": 2e-9, "width": 1e-6 });
        let cases = [
            (json!({ "type": "constant", "value": -3.3 }), None, "DC", "dc=-3.3"),
            (
                json!({ "type": "sine", "offset": 1, "amplitude": 0.1, "frequency": 5e6 }),
                None,
                "SIN",
                "dc=1 ampl=0.1 f=5e6",
            ),
            (pulses, Some(1e-2), "PULSE", "y1=0 y2=5 td=0 tr=1e-9 tf=1e-9 tw=1e-6 per=3e-6"),
            (slow, Some(1.0), "PULSE", "y1=0 y2=5 td=0 tr=1e-6 tf=1e-6 tw=1 per=3"),
            (step.clone(), Some(1.0), "PULSE", "y1=-1 y2=5 td=0.001 tr=1e-6 tf=1e-6 tw=1e9"),
            (step, None, "PULSE", "y1=-1 y2=5 td=0.001 tr=1e-9 tf=1e-9 tw=1e9"),
            (single, None, "PULSE", "y1=0 y2=5 td=0 tr=1e-9 tf=2e-9 tw=1e-6"),
            (json!({ "type": "points", "points": [[0, 0], [1e-6, 5]] }), None, "PWL", "pwl=\"0 0 1e-6 5\""),
            (json!({ "type": "points", "points": [[1, 2], [3, 4]] }), None, "PWL", "pwl=\"0 2 1 2 3 4\""),
        ];
        for (signal, duration, kind, params) in cases {
            assert_eq!(written(signal, duration), (kind, params.to_owned()));
        }
    }
}
