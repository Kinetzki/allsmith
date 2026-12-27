//! Makes test setups of KiCad's simulation commands and of the sources that are drawn (A327, A410).

use allsmith_electronics_model::{
    Calculation, NetName, Place, Quantity, Series, Signal, Source, Start, Supplied, Swept, TestSetup, Variation,
};

use super::{
    commands::Command,
    part::Ends,
    sources::{Drawn, Times},
};

/// The fewest that KiCad's simulator takes over the whole time.
const FEWEST_STEPS: f64 = 50.0;
/// Those that a calculation without a wish has here at least.
const USUAL_STEPS: f64 = 1000.0;
const USUAL_POINTS: u16 = 20;
const MOST_POINTS: f64 = 1000.0;
/// Of a value that changes from one calculation to the next (A315).
const MOST_VALUES: u32 = 50;
const MOST_TEMPERATURES: u32 = 20;
/// Of the values that a command names, no fewer than these are kept.
const FEWEST_KEPT: u32 = 15;

/// A source that stands in the circuit as a component.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DrawnSource {
    pub reference: String,
    pub drawn: Drawn,
    pub ends: Ends,
}

/// What the commands find in the circuit.
#[derive(Debug, Clone, Default)]
pub(crate) struct Bench<'b> {
    pub zero: Option<NetName>,
    pub sources: Vec<&'b DrawnSource>,
    /// The references of the resistors that are simulated with their value.
    pub resistors: Vec<&'b str>,
    /// Of the first calculation over time.
    pub times: Option<Times>,
}

impl DrawnSource {
    /// As it is in a test setup. None when it gives something that is not possible there.
    pub fn in_setup(&self, times: Option<Times>) -> Option<Source> {
        let source = self.with(self.drawn.signal(times)?);
        setup(None, vec![source.clone()]).check().is_ok().then_some(source)
    }

    fn with(&self, signal: Signal) -> Source {
        let place = |number: &str| Place::Pin(format!("{}.{number}", self.reference));
        Source {
            name: self.reference.clone(),
            plus: place(&self.ends.plus),
            minus: Some(place(&self.ends.minus)),
            gives: if self.drawn.is_current { Supplied::Current(signal) } else { Supplied::Voltage(signal) },
            inner_resistance: None,
        }
    }

    /// What it is called in commands.
    fn is_called(&self, name: &str) -> bool {
        is_called(&self.reference, if self.drawn.is_current { 'I' } else { 'V' }, name)
    }
}

/// KiCad puts the letter of its kind in front of a reference that begins with another one.
fn is_called(reference: &str, letter: char, name: &str) -> bool {
    let name = name.to_lowercase();
    let reference = reference.to_lowercase();
    name == reference || name.strip_prefix(letter.to_ascii_lowercase()).is_some_and(|rest| rest == reference)
}

/// At rest, with nothing but its sources.
fn setup(zero: Option<NetName>, sources: Vec<Source>) -> TestSetup {
    TestSetup {
        zero,
        sources,
        loads: Vec::new(),
        calculation: Calculation::AtRest,
        currents: Vec::new(),
        measurements: Vec::new(),
        variation: None,
    }
}

impl Bench<'_> {
    /// Also says what of the command has no place in a setup. Fails when nothing of it has.
    pub fn setup(&self, command: &Command) -> Result<(TestSetup, Vec<&'static str>), String> {
        let mut lost = Vec::new();
        let mut times = self.times;
        // The source whose value changes from one calculation to the next.
        let mut changed = None;
        let (mut calculation, mut variation) = (Calculation::AtRest, None);
        match command {
            Command::AtRest => {}
            Command::OverTime { step, end, start, largest_step, from_zero } => {
                times = Some(Times { step: *step, duration: *end });
                if *start > 0.0 {
                    lost.push("times from which a simulation is recorded");
                }
                let longest = largest_step.unwrap_or_else(|| step.min((end - start) / FEWEST_STEPS));
                let is_usual = largest_step.is_none() && longest >= end / USUAL_STEPS;
                calculation = Calculation::OverTime {
                    duration: quantity(*end)?,
                    start: if *from_zero { Start::FromZero } else { Start::AtRest },
                    largest_step: (!is_usual).then(|| quantity(longest.min(*end))).transpose()?,
                };
            }
            Command::OverFrequency { from, to, points_per_decade } => {
                let mut inputs = self.sources.iter().filter(|source| source.drawn.small.is_some());
                let input = inputs.next().ok_or("no source gives a small signal")?;
                if inputs.next().is_some() {
                    lost.push("small signals of further sources");
                }
                if input.drawn.small != Some([1.0, 0.0]) {
                    lost.push("sizes and phases of small signals");
                }
                if points_per_decade.is_none() {
                    lost.push("even distances between frequencies");
                }
                let points = points_per_decade.map(|points| points.round().clamp(1.0, MOST_POINTS) as u16);
                calculation = Calculation::OverFrequency {
                    from: quantity(*from)?,
                    to: quantity(*to)?,
                    points_per_decade: points.unwrap_or(USUAL_POINTS),
                    input: input.reference.clone(),
                };
            }
            Command::Sweep { of, from, to, step, has_second } => {
                if *has_second {
                    lost.push("second values that change");
                }
                let source = self.sources.iter().find(|source| source.is_called(of));
                let resistor = self.resistors.iter().find(|reference| is_called(reference, 'R', of));
                let is_temperature = of.eq_ignore_ascii_case("TEMP");
                let most = if is_temperature { MOST_TEMPERATURES } else { MOST_VALUES };
                let (values, is_whole) = series(*from, *to, *step, most)?;
                if !is_whole {
                    lost.push("values in between of one that changes");
                }
                let of = match (source, resistor) {
                    _ if is_temperature => None,
                    (Some(source), _) => Some(Swept::Source(source.reference.clone())),
                    (_, Some(reference)) => Some(Swept::Component((*reference).to_owned())),
                    _ => return Err(format!("{of} is neither a source nor a resistor with a value")),
                };
                changed = source.filter(|_| !is_temperature);
                variation = Some(match of {
                    None => Variation::Temperatures { values },
                    Some(of) => Variation::Sweep { of, values },
                });
            }
        }
        let is_changed = |source: &DrawnSource| changed.is_some_and(|changed| changed.reference == source.reference);
        let given = |source: &&DrawnSource| {
            if is_changed(source) {
                return Ok(source.with(Signal::Constant { value: quantity(source.drawn.at_rest())? }));
            }
            source
                .in_setup(times)
                .ok_or_else(|| format!("{} gives something that it cannot give then", source.reference))
        };
        let sources = self.sources.iter().map(given).collect::<Result<_, _>>()?;
        let setup = TestSetup { calculation, variation, ..setup(self.zero.clone(), sources) };
        setup.check().map_err(|reason| reason.to_string())?;
        Ok((setup, lost))
    }
}

fn quantity(value: f64) -> Result<Quantity, String> {
    Quantity::try_from(value).map_err(|reason| format!("a value {reason}"))
}

/// As many of the values as there may be, with the same distance between them, and whether these are all.
fn series(from: f64, to: f64, step: f64, most: u32) -> Result<(Series, bool), String> {
    // A little more, because 0.3 / 0.1 is less than 3.
    let steps = ((to - from) / step + 1e-6).floor();
    if !(1.0..1e9).contains(&steps) {
        return Err("it has no second value".to_owned());
    }
    let last = from + step * steps;
    let last = if (last - to).abs() < 1e-6 * step.abs() { to } else { last };
    let (steps, most) = (steps as u32, most - 1);
    let every = (steps.div_ceil(most)..=steps / FEWEST_KEPT).find(|every| steps % every == 0);
    let kept = every.map_or(most.min(steps), |every| steps / every);
    let values = Series::Range { from: quantity(from)?, to: quantity(last)?, count: kept as u16 + 1 };
    Ok((values, kept == steps))
}
