//! Places on an axis, also between two points of a curve.

/// How far the simulator may be from the end that it was given.
const ROUNDING: f64 = 1e-9;

/// The scale on which a curve is straight from one point to the next.
pub type Scale = fn(f64) -> f64;

pub const EVEN: Scale = |place| place;
pub const LOGARITHMIC: Scale = f64::log10;

pub struct Spot {
    before: usize,
    /// Of the way to the next point.
    pub share: f64,
}

impl Spot {
    /// None before the first point and after the last one.
    pub fn find(places: &[f64], wanted: f64, scale: Scale) -> Option<Self> {
        let last = places.len().checked_sub(1)?;
        let after = places.partition_point(|place| *place < wanted);
        if after > last {
            let is_there = wanted - places[last] <= ROUNDING * wanted.abs();
            return is_there.then_some(Self { before: last, share: 0.0 });
        }
        if places[after] == wanted {
            return Some(Self { before: after, share: 0.0 });
        }
        let before = after.checked_sub(1)?;
        let [start, end] = [before, after].map(|index| scale(places[index]));
        Some(Self { before, share: (scale(wanted) - start) / (end - start) })
    }

    pub fn value(&self, values: &[f64]) -> f64 {
        let [start, end] = self.ends(values);
        start + (end - start) * self.share
    }

    /// The values before and after it.
    pub fn ends(&self, values: &[f64]) -> [f64; 2] {
        let start = values[self.before];
        [start, if self.share == 0.0 { start } else { values[self.before + 1] }]
    }
}

/// The points from one place to another, beginning and ending exactly there. A curve that begins later begins with its
/// first point, because the simulator does not record the moment of switching on. None when it ends earlier.
pub fn cut(places: &[f64], values: &[f64], [from, to]: [f64; 2], scale: Scale) -> Option<Vec<[f64; 2]>> {
    let from = from.max(*places.first()?);
    let [start, end] = [from, to].map(|place| Spot::find(places, place, scale));
    let (start, end) = (start?.value(values), end?.value(values));
    let inner = places.partition_point(|place| *place <= from)..places.partition_point(|place| *place < to);
    let mut points = Vec::with_capacity(inner.len() + 2);
    points.push([from, start]);
    points.extend(inner.map(|index| [places[index], values[index]]));
    points.push([to, end]);
    Some(points)
}
