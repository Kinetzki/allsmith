use allsmith_doc_checks::{DocError, ensure, invalid};
use allsmith_electronics_model::{
    ComponentId, Passive, Signal, Supplied, Swept, TestSetup, Tolerances, Variation, Way, same_reference,
};
use allsmith_simulation_state::{
    AtValue, ChangedValue, Changes, Influence, PartValue, Tolerated, Unit, UnreadTolerance, Varied, rounded,
};

use crate::{random::Random, tolerance::percent};

/// Of "extremes" (A316).
const MOST_EXTREME_RUNS: usize = 500;
/// Stands where a changed value has the name of its part.
const TEMPERATURE: &str = "temperature";
/// Parts that a result lists for each measurement.
const MOST_INFLUENCES: usize = 10;

/// What a run has brought: a value for each measurement, or none.
pub type Measurements = Vec<Option<f64>>;

/// The runs of a simulation. "Extremes" decides about the last ones once the first are measured.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    kind: Kind,
    /// With a tolerance above zero, or the one that is swept.
    varying: Vec<Varying>,
    tolerated: Option<Tolerated>,
}

#[derive(Debug, Clone, PartialEq)]
enum Kind {
    AsDrawn,
    Sweep(Vec<f64>),
    Temperatures(Vec<f64>),
    Extremes { measurements: usize },
    Random { runs: usize, starting_number: u32 },
}

#[derive(Debug, Clone, PartialEq)]
struct Varying {
    what: What,
    /// A reference, or the name of a source.
    name: String,
    /// As it is drawn, or as the test setup says.
    value: f64,
    unit: Unit,
    /// A part of the value, up and down.
    tolerance: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum What {
    Component(ComponentId),
    /// By its place in the test setup.
    Source(usize),
}

/// `parts` are the resistors, capacitors and inductors that are simulated with their value.
pub fn plan(setup: &TestSetup, parts: &[PartValue]) -> Result<Plan, DocError> {
    setup.check()?;
    let only = |kind| Plan { kind, varying: Vec::new(), tolerated: None };
    match &setup.variation {
        None => Ok(only(Kind::AsDrawn)),
        Some(Variation::Temperatures { values }) => Ok(only(Kind::Temperatures(values.values()))),
        Some(Variation::Sweep { of, values }) => {
            let values = values.values();
            let varying = vec![swept(setup, parts, of, &values)?];
            Ok(Plan { kind: Kind::Sweep(values), varying, tolerated: None })
        }
        Some(Variation::Tolerances { way, of }) => {
            let (varying, tolerated) = tolerated(setup, parts, of);
            let nothing = "nothing in this circuit has a tolerance, so there is nothing to try out";
            ensure(!varying.is_empty(), "variation.of", nothing)?;
            let kind = match way {
                Way::Random { runs, starting_number } => {
                    Kind::Random { runs: usize::from(*runs), starting_number: *starting_number }
                }
                Way::Extremes => {
                    let measurements = setup.measurements.len();
                    ensure(measurements > 0, "measurements", "must not be empty for the way \"extremes\"")?;
                    let runs = 1 + varying.len() + 2 * measurements;
                    let reason = format!(
                        "would take {runs} runs, and {MOST_EXTREME_RUNS} are the most. Measure less, or give fewer \
                         parts a tolerance"
                    );
                    ensure(runs <= MOST_EXTREME_RUNS, "variation.way", &reason)?;
                    Kind::Extremes { measurements }
                }
            };
            Ok(Plan { kind, varying, tolerated: Some(tolerated) })
        }
    }
}

fn swept(setup: &TestSetup, parts: &[PartValue], of: &Swept, values: &[f64]) -> Result<Varying, DocError> {
    match of {
        Swept::Component(reference) => {
            let part = parts.iter().find(|part| same_reference(&part.reference, reference)).ok_or_else(|| {
                let reason =
                    format!("{reference} is no resistor, capacitor or inductor that is simulated with its value");
                invalid("variation.of.component", reason)
            })?;
            let is_possible = |value: &f64| *value > 0.0 || *value == 0.0 && part.kind == Passive::Resistor;
            let reason = "must be above 0, and only a resistor can also have 0";
            ensure(values.iter().all(is_possible), "variation.values", reason)?;
            Ok(Varying::from(part))
        }
        Swept::Source(name) => {
            let mut sources = constant_sources(setup);
            let missing = || invalid("variation.of.source", "must be the name of a source with a constant value");
            sources.find(|source| source.name == *name).ok_or_else(missing)
        }
    }
}

/// The field of a component counts before what the test setup says for its kind (D81).
fn tolerated(setup: &TestSetup, parts: &[PartValue], of: &Tolerances) -> (Vec<Varying>, Tolerated) {
    let (mut varying, mut tolerated) = (Vec::new(), Tolerated::default());
    for part in parts {
        let of_kind = match part.kind {
            Passive::Resistor => of.resistors,
            Passive::Capacitor => of.capacitors,
            Passive::Inductor => of.inductors,
        };
        let found = match part.tolerance.as_deref().filter(|text| !text.trim().is_empty()) {
            None => of_kind.map(|percent| percent.get()),
            Some(text) => {
                let found = percent(text);
                if found.is_none() {
                    let PartValue { component, reference, .. } = part.clone();
                    tolerated.unreadable.push(UnreadTolerance { component, reference, text: text.to_owned() });
                    continue;
                }
                found
            }
        };
        match found {
            Some(percent) => varying.push(Varying { tolerance: percent / 100.0, ..part.into() }),
            None => tolerated.without += 1,
        }
    }
    if let Some(percent) = of.sources {
        let tolerance = percent.get() / 100.0;
        varying.extend(constant_sources(setup).map(|source| Varying { tolerance, ..source }));
    }
    tolerated.with = varying.len();
    varying.retain(|part| part.tolerance > 0.0 && part.value != 0.0);
    (varying, tolerated)
}

fn constant_sources(setup: &TestSetup) -> impl Iterator<Item = Varying> + '_ {
    setup.sources.iter().enumerate().filter_map(|(place, source)| {
        let (signal, unit) = match &source.gives {
            Supplied::Voltage(signal) => (signal, Unit::Volts),
            Supplied::Current(signal) => (signal, Unit::Amperes),
        };
        let Signal::Constant { value } = signal else { return None };
        let what = What::Source(place);
        Some(Varying { what, name: source.name.clone(), value: value.get(), unit, tolerance: 0.0 })
    })
}

impl Plan {
    /// What is different in the next run, after those that are measured already. None when there are no more.
    pub fn next(&self, measured: &[Measurements]) -> Option<Changes> {
        let run = measured.len();
        match &self.kind {
            Kind::AsDrawn => (run == 0).then(Changes::default),
            Kind::Sweep(values) => values.get(run).map(|value| changes([(&self.varying[0], *value)])),
            Kind::Temperatures(values) => {
                values.get(run).map(|value| Changes { temperature: Some(*value), ..Changes::default() })
            }
            // The first one is as drawn, to compare the others with.
            Kind::Random { .. } | Kind::Extremes { .. } if run == 0 => Some(Changes::default()),
            Kind::Random { runs, starting_number } => {
                let mut random = Random::of_run(*starting_number, run);
                let values = self.varying.iter().map(|part| (part, part.towards(random.next())));
                (run <= *runs).then(|| changes(values))
            }
            Kind::Extremes { .. } => self.next_extreme(measured),
        }
    }

    /// First each part goes to its upper end by itself. Then, for each measurement, all of them go where they push it
    /// down, and where they push it up (D80).
    fn next_extreme(&self, measured: &[Measurements]) -> Option<Changes> {
        let decidable = decidable(measured);
        let run = measured.len() - 1;
        if let Some(part) = self.varying.get(run) {
            return (!decidable.is_empty()).then(|| changes([(part, part.towards(1.0))]));
        }
        let last = run - self.varying.len();
        let (measurement, direction) = (*decidable.get(last / 2)?, if last.is_multiple_of(2) { -1.0 } else { 1.0 });
        let pushing = self.varying.iter().enumerate().filter_map(|(place, part)| {
            let change = change(measured, place, measurement).filter(|change| *change != 0.0)?;
            Some((part, part.towards(direction * change.signum())))
        });
        Some(changes(pushing))
    }

    /// How many runs there are, or can be as long as nothing is measured.
    pub fn count(&self, measured: &[Measurements]) -> usize {
        match &self.kind {
            Kind::AsDrawn => 1,
            Kind::Sweep(values) | Kind::Temperatures(values) => values.len(),
            Kind::Random { runs, .. } => 1 + runs,
            Kind::Extremes { measurements } => {
                let decidable = if measured.is_empty() { *measurements } else { decidable(measured).len() };
                if decidable == 0 { 1 } else { 1 + self.varying.len() + 2 * decidable }
            }
        }
    }

    /// Whether the test setup asks for more than the circuit as it is drawn.
    pub fn has_variation(&self) -> bool {
        self.kind != Kind::AsDrawn
    }

    /// Whether the circuit as it is drawn is always among them, as the first.
    pub fn begins_as_drawn(&self) -> bool {
        matches!(self.kind, Kind::AsDrawn | Kind::Extremes { .. } | Kind::Random { .. })
    }

    /// Whose values are different in each run, the values and their unit. None with tolerances, where many are.
    fn chosen(&self) -> Option<(&str, &[f64], Unit)> {
        match &self.kind {
            Kind::Sweep(values) => Some((&self.varying[0].name, values, self.varying[0].unit)),
            Kind::Temperatures(values) => Some((TEMPERATURE, values, Unit::Celsius)),
            Kind::AsDrawn | Kind::Extremes { .. } | Kind::Random { .. } => None,
        }
    }

    /// The value that a sweep or temperatures have for this run, counted from 1.
    pub fn swept(&self, run: usize) -> Option<ChangedValue> {
        let (name, values, unit) = self.chosen()?;
        Some(ChangedValue { name: name.to_owned(), value: *values.get(run.checked_sub(1)?)?, unit })
    }

    /// In words of people.
    pub fn changed(&self, changes: &Changes) -> Vec<ChangedValue> {
        let part = |part: &Varying| {
            let value = match &part.what {
                What::Component(component) => changes.components.get(component),
                What::Source(place) => changes.sources.get(place),
            };
            value.map(|value| ChangedValue { name: part.name.clone(), value: *value, unit: part.unit })
        };
        let warm = |value| ChangedValue { name: TEMPERATURE.to_owned(), value, unit: Unit::Celsius };
        self.varying.iter().filter_map(part).chain(changes.temperature.map(warm)).collect()
    }

    /// What the variation has shown by now.
    pub fn varied(&self, measured: &[Measurements]) -> Varied {
        if let Some((name, values, unit)) = self.chosen() {
            let at_value = |(run, (measured, value)): (usize, (&Measurements, &f64))| AtValue {
                run: run + 1,
                value: *value,
                measured: measured.clone(),
            };
            let values = measured.iter().zip(values).enumerate().map(at_value).collect();
            return Varied { name: Some(name.to_owned()), unit: Some(unit), values, tolerances: None };
        }
        let mut tolerances = self.tolerated.clone();
        if let (Kind::Extremes { measurements }, Some(tolerated)) = (&self.kind, &mut tolerances) {
            tolerated.influences = (0..*measurements).map(|number| self.influences(measured, number)).collect();
        }
        Varied { tolerances, ..Varied::default() }
    }

    fn influences(&self, measured: &[Measurements], measurement: usize) -> Vec<Influence> {
        let mut influences: Vec<Influence> = self
            .varying
            .iter()
            .enumerate()
            .filter_map(|(place, part)| Some((part, change(measured, place, measurement)?)))
            .filter(|(_, change)| *change != 0.0)
            .map(|(part, change)| Influence { part: part.name.clone(), change: rounded(change) })
            .collect();
        influences.sort_by(|a, b| b.change.abs().total_cmp(&a.change.abs()));
        influences.truncate(MOST_INFLUENCES);
        influences
    }
}

/// The measurements that have a value as drawn. Of the others nobody can tell what pushes them.
fn decidable(measured: &[Measurements]) -> Vec<usize> {
    let as_drawn = measured.first().into_iter().flatten().enumerate();
    as_drawn.filter_map(|(measurement, value)| value.map(|_| measurement)).collect()
}

/// What a part does to a measurement at its upper end. None as long as nobody knows.
fn change(measured: &[Measurements], part: usize, measurement: usize) -> Option<f64> {
    let value = |run: usize| *measured.get(run)?.get(measurement)?;
    Some(value(part + 1)? - value(0)?)
}

fn changes<'a>(values: impl IntoIterator<Item = (&'a Varying, f64)>) -> Changes {
    let mut changes = Changes::default();
    for (part, value) in values {
        match part.what {
            What::Component(component) => drop(changes.components.insert(component, value)),
            What::Source(place) => drop(changes.sources.insert(place, value)),
        }
    }
    changes
}

impl Varying {
    /// From -1 for its lower end to 1 for its upper end.
    fn towards(&self, end: f64) -> f64 {
        self.value * (1.0 + self.tolerance * end)
    }
}

impl From<&PartValue> for Varying {
    fn from(part: &PartValue) -> Self {
        let PartValue { component, reference, kind, value, tolerance: _ } = part.clone();
        Self { what: What::Component(component), name: reference, value, unit: kind.into(), tolerance: 0.0 }
    }
}
