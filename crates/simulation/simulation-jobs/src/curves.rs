//! The curves of finished simulations, small enough to be shown.

use std::collections::BTreeSet;

use allsmith_curve_meter::{angles, gains, thin};
use allsmith_electronics_model::NetName;
use allsmith_session::{ErrorCode, SessionError};
use allsmith_simulation_state::{Axis, Basis, Curves, Unit, Values};
use serde::Serialize;

/// All that are kept together (A301).
pub const MOST_BYTES: usize = 1_000_000_000;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CurvesRequest {
    /// All that were recorded, when it is empty. One that is named twice comes once.
    pub of: Vec<Recorded>,
    /// From and to, in seconds or hertz. The whole curve when left out.
    pub part: Option<[f64; 2]>,
    /// At most, for each curve.
    pub points: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Recorded {
    /// The voltage of a net.
    Net(NetName),
    /// The current into a pin such as `R1.1`.
    Current(String),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ShownCurves {
    /// Seconds or hertz. None at rest.
    pub axis: Option<Unit>,
    pub curves: Vec<Curve>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Curve {
    #[serde(flatten)]
    pub of: Recorded,
    /// Over frequency there are two curves of each: in dB, and as an angle.
    pub unit: Unit,
    /// Nothing holds this net at a voltage, so the curve means nothing (A306).
    #[serde(rename = "held", skip_serializing_if = "std::ops::Not::not")]
    pub is_held: bool,
    #[serde(flatten)]
    pub shown: Shown,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Shown {
    /// At rest.
    Value(f64),
    /// Each with its place on the axis.
    Points(Vec<[f64; 2]>),
}

pub fn shown(curves: &Curves, basis: &Basis, request: &CurvesRequest) -> Result<ShownCurves, SessionError> {
    let axis = match curves.axis {
        Axis::AtRest if request.part.is_some() => {
            return Err(SessionError::new(ErrorCode::InvalidArgs, "a simulation at rest has no parts"));
        }
        Axis::AtRest => None,
        Axis::Time(_) => Some(Unit::Seconds),
        Axis::Frequency(_) => Some(Unit::Hertz),
    };
    let all: Vec<Recorded>;
    let wanted = if request.of.is_empty() {
        let nets = curves.nets.keys().cloned().map(Recorded::Net);
        all = nets.chain(curves.currents.keys().cloned().map(Recorded::Current)).collect();
        &all
    } else {
        &request.of
    };
    let (mut found, mut known) = (Vec::new(), BTreeSet::new());
    for of in wanted.iter().filter(|of| known.insert(*of)) {
        let (values, unit) = match of {
            Recorded::Net(net) => (curves.nets.get(net), Unit::Volts),
            Recorded::Current(pin) => (curves.currents.get(pin), Unit::Amperes),
        };
        let values = values.ok_or_else(|| not_recorded(of, basis))?;
        let is_held = matches!(of, Recorded::Net(net) if basis.held.contains(net));
        let mut add = |unit, values: &[f64]| -> Result<(), SessionError> {
            let shown = match curves.axis {
                Axis::AtRest => Shown::Value(values[0]),
                Axis::Time(_) | Axis::Frequency(_) => {
                    let thinned = thin(&curves.axis, values, request.part, request.points);
                    Shown::Points(thinned.ok_or_else(|| outside(&curves.axis))?)
                }
            };
            found.push(Curve { of: of.clone(), unit, is_held, shown });
            Ok(())
        };
        match values {
            Values::Real(values) => add(unit, values)?,
            Values::Complex(values) => {
                add(Unit::Decibels, &gains(values))?;
                add(Unit::Degrees, &angles(values))?;
            }
        }
    }
    Ok(ShownCurves { axis, curves: found })
}

fn not_recorded(of: &Recorded, basis: &Basis) -> SessionError {
    let message = match of {
        Recorded::Net(net) if *net == basis.zero => format!("{net} is the net that counts as 0 V, so it has no curve"),
        Recorded::Net(net) => format!("the simulated circuit has no net {net}"),
        Recorded::Current(pin) => {
            format!("no current into {pin} was recorded; name it in the `currents` of a test setup")
        }
    };
    SessionError::new(ErrorCode::NotFound, message)
}

fn outside(axis: &Axis) -> SessionError {
    let places = match axis {
        Axis::AtRest => &Vec::new(),
        Axis::Time(places) | Axis::Frequency(places) => places,
    };
    let [first, last] = [places.first(), places.last()].map(|place| place.copied().unwrap_or_default());
    let message = format!("nothing was recorded in this part; the curves go from {first} to {last}");
    SessionError::new(ErrorCode::InvalidArgs, message)
}

/// How many of the oldest have to go, so that the others have room. The newest always stays.
pub fn too_many(sizes: &[usize], most: usize) -> usize {
    let mut room = most;
    let fits = |size: &&usize| {
        let fits = **size <= room;
        room = room.saturating_sub(**size);
        fits
    };
    let kept = sizes.iter().rev().take_while(fits).count();
    sizes.len() - kept.max(1).min(sizes.len())
}

#[cfg(test)]
mod tests {
    use super::too_many;

    #[test]
    fn a301_the_oldest_curves_make_room_for_new_ones() {
        for (sizes, expected) in [
            (vec![], 0),
            (vec![10], 0),
            (vec![11], 0),
            (vec![4, 4, 2], 0),
            (vec![4, 4, 3], 1),
            (vec![1, 11], 1),
            (vec![1, 11, 1], 2),
            (vec![5, 1, 10], 2),
        ] {
            assert_eq!(too_many(&sizes, 10), expected, "{sizes:?}");
        }
    }
}
