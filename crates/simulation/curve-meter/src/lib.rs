//! Measures curves.

use allsmith_electronics_model::{Measurement, NetName, Place, Reading};
use allsmith_simulation_state::{Axis, Basis, Curves, Measured, NoValue, Outcome, Voltages};

/// What each measurement of the test setup finds in the curves, in their order.
pub fn measure(curves: &Curves, basis: &Basis, measurements: &[Measurement]) -> Vec<Measured> {
    let measured = |measurement: &Measurement| {
        let outcome = value(curves, basis, measurement).map_or_else(Outcome::NoValue, Outcome::Volts);
        Measured { name: measurement.name.clone(), outcome }
    };
    measurements.iter().map(measured).collect()
}

fn value(curves: &Curves, basis: &Basis, measurement: &Measurement) -> Result<f64, NoValue> {
    let place = match (&measurement.value, &curves.axis) {
        (Reading::AtRest, Axis::AtRest) => Between { before: 0, share: 0.0 },
        (Reading::AtTime { time }, Axis::Time(points)) => {
            Between::find(points, time.get()).ok_or(NoValue::OutsideTheSimulation)?
        }
        _ => return Err(NoValue::OtherCalculation),
    };
    let voltage = |end: Option<&Place>| match end {
        Some(Place::Net(net)) => voltage(curves, basis, net, &place),
        None => Ok(0.0),
    };
    Ok(voltage(Some(&measurement.plus))? - voltage(measurement.minus.as_ref())?)
}

fn voltage(curves: &Curves, basis: &Basis, net: &NetName, place: &Between) -> Result<f64, NoValue> {
    if *net == basis.zero {
        return Ok(0.0);
    }
    if basis.held.contains(net) {
        return Err(NoValue::NetIsHeld);
    }
    match curves.nets.get(net).ok_or(NoValue::NoSuchNet)? {
        Voltages::Real(values) => Ok(place.value(values)),
        Voltages::Complex(_) => Err(NoValue::OtherCalculation),
    }
}

/// A place between two points of a curve.
struct Between {
    before: usize,
    /// Of the way to the next point.
    share: f64,
}

impl Between {
    /// None before the first point and after the last one.
    fn find(points: &[f64], wanted: f64) -> Option<Self> {
        let after = points.partition_point(|point| *point < wanted);
        let next = *points.get(after)?;
        if next == wanted {
            return Some(Self { before: after, share: 0.0 });
        }
        let before = after.checked_sub(1)?;
        Some(Self { before, share: (wanted - points[before]) / (next - points[before]) })
    }

    fn value(&self, values: &[f64]) -> f64 {
        let start = values[self.before];
        if self.share == 0.0 { start } else { start + (values[self.before + 1] - start) * self.share }
    }
}
