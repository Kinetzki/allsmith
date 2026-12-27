//! The curves of finished simulations, small enough to be shown.

use std::{borrow::Cow, collections::BTreeSet};

use allsmith_curve_meter::{angles, gains, thin};
use allsmith_electronics_model::NetName;
use allsmith_session::{ErrorCode, SessionError};
use allsmith_simulation_state::{Axis, Basis, Curves, Unit, Values};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::kept::Kept;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CurvesRequest {
    /// All that were recorded, when it is empty. One that is named twice comes once.
    pub of: Vec<Recorded>,
    /// Of several, all that have kept their curves, when it is empty.
    pub runs: Vec<usize>,
    /// From and to, in seconds or hertz. The whole curve when left out.
    pub part: Option<[f64; 2]>,
    /// At most, for each curve.
    pub points: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "simulation/")]
pub enum Recorded {
    /// The voltage of a net.
    Net(NetName),
    /// The current into a pin such as `R1.1`.
    Current(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct ShownCurves {
    /// Seconds or hertz. None at rest.
    pub axis: Option<Unit>,
    pub curves: Vec<Curve>,
    /// What was asked for, but has no curve in this simulation.
    pub missing: Vec<MissingCurve>,
    /// Runs that were asked for, but have no curves. Either they have failed, or nothing in them was farthest off.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<usize>>")]
    pub missing_runs: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct MissingCurve {
    #[serde(flatten)]
    pub of: Recorded,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct Curve {
    #[serde(flatten)]
    pub of: Recorded,
    /// None when the simulation has only one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub run: Option<usize>,
    /// Over frequency there are two curves of each: in dB, and as an angle.
    pub unit: Unit,
    /// Nothing holds this net at a voltage, so the curve means nothing (A306).
    #[serde(rename = "held", skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub is_held: bool,
    #[serde(flatten)]
    pub shown: Shown,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "simulation/")]
pub enum Shown {
    /// At rest.
    Value(f64),
    /// Each with its place on the axis.
    Points(Vec<[f64; 2]>),
}

pub fn shown(kept: &Kept, basis: &Basis, request: &CurvesRequest) -> Result<ShownCurves, SessionError> {
    let axis = kept.curves.values().next().map(|curves| &curves.axis);
    axis.map_or(Ok(()), |axis| check_part(axis, request.part))?;
    let axis = match axis {
        None | Some(Axis::AtRest) => None,
        Some(Axis::Time(_)) => Some(Unit::Seconds),
        Some(Axis::Frequency(_)) => Some(Unit::Hertz),
    };
    let known = kept.curves.keys();
    let runs = if request.runs.is_empty() { known.collect() } else { request.runs.iter().collect::<BTreeSet<_>>() };
    let missing_runs = runs.iter().filter(|run| !kept.curves.contains_key(**run)).map(|run| **run).collect();
    let runs: Vec<(usize, &Curves)> = runs.into_iter().filter_map(|run| Some((*run, kept.curves.get(run)?))).collect();
    let mut shown = ShownCurves { axis, curves: Vec::new(), missing: Vec::new(), missing_runs };
    // What was recorded is the same in all of them.
    let Some((_, first)) = runs.first() else { return Ok(shown) };
    for of in wanted(&request.of, first) {
        if of.find(first).is_none() {
            shown.missing.push(MissingCurve { of: of.clone(), reason: not_recorded(&of, basis) });
        }
        let is_held = matches!(&of, Recorded::Net(net) if basis.held.contains(net));
        for (run, curves) in &runs {
            let run = kept.plan.has_variation().then_some(*run);
            let found = of.find(curves).map(readable).into_iter().flatten();
            for (unit, values) in units(&of, &curves.axis).iter().zip(found) {
                let (of, unit) = (of.clone(), *unit);
                shown.curves.push(Curve { of, run, unit, is_held, shown: thinned(&curves.axis, &values, request)? });
            }
        }
    }
    Ok(shown)
}

pub fn check_part(axis: &Axis, part: Option<[f64; 2]>) -> Result<(), SessionError> {
    if matches!(axis, Axis::AtRest) && part.is_some() {
        return Err(SessionError::new(ErrorCode::InvalidArgs, "a simulation at rest has no parts"));
    }
    Ok(())
}

/// Each of them once, and all that were recorded when there are none.
pub fn wanted(of: &[Recorded], curves: &Curves) -> Vec<Recorded> {
    if of.is_empty() {
        let nets = curves.nets.keys().cloned().map(Recorded::Net);
        return nets.chain(curves.currents.keys().cloned().map(Recorded::Current)).collect();
    }
    let mut known = BTreeSet::new();
    of.iter().filter(|of| known.insert(*of)).cloned().collect()
}

impl Recorded {
    pub fn find<'a>(&self, curves: &'a Curves) -> Option<&'a Values> {
        match self {
            Self::Net(net) => curves.nets.get(net),
            Self::Current(pin) => curves.currents.get(pin),
        }
    }
}

/// Of the curves that `readable` makes of it.
pub fn units(of: &Recorded, axis: &Axis) -> &'static [Unit] {
    match (axis, of) {
        (Axis::Frequency(_), _) => &[Unit::Decibels, Unit::Degrees],
        (_, Recorded::Net(_)) => &[Unit::Volts],
        (_, Recorded::Current(_)) => &[Unit::Amperes],
    }
}

pub fn readable(values: &Values) -> Vec<Cow<'_, [f64]>> {
    match values {
        Values::Real(values) => vec![values.into()],
        Values::Complex(values) => vec![gains(values).into(), angles(values).into()],
    }
}

fn thinned(axis: &Axis, values: &[f64], request: &CurvesRequest) -> Result<Shown, SessionError> {
    match axis {
        Axis::AtRest => Ok(Shown::Value(values[0])),
        Axis::Time(_) | Axis::Frequency(_) => {
            thin(axis, values, request.part, request.points).map(Shown::Points).ok_or_else(|| outside(axis))
        }
    }
}

pub fn not_recorded(of: &Recorded, basis: &Basis) -> String {
    match of {
        Recorded::Net(net) if *net == basis.zero => format!("{net} is the net that counts as 0 V, so it has no curve"),
        Recorded::Net(net) => format!("the simulated circuit has no net {net}"),
        Recorded::Current(pin) => {
            format!("no current into {pin} was recorded; name it in the `currents` of a test setup")
        }
    }
}

pub fn outside(axis: &Axis) -> SessionError {
    let places = match axis {
        Axis::AtRest => &Vec::new(),
        Axis::Time(places) | Axis::Frequency(places) => places,
    };
    let [first, last] = [places.first(), places.last()].map(|place| place.copied().unwrap_or_default());
    let message = format!("nothing was recorded in this part; the curves go from {first} to {last}");
    SessionError::new(ErrorCode::InvalidArgs, message)
}
