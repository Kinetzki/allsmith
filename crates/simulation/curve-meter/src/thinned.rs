use allsmith_simulation_state::Axis;

use crate::spot::{EVEN, LOGARITHMIC, cut};

/// A curve with at most so many points, at least 4, each with its place on the axis. The highest and lowest point of
/// every stretch stay where they are, so nothing narrow gets lost (A312). None when nothing of the curve is in that part.
pub fn thin(axis: &Axis, values: &[f64], part: Option<[f64; 2]>, points: usize) -> Option<Vec<[f64; 2]>> {
    let (places, scale) = match axis {
        Axis::AtRest => return None,
        Axis::Time(times) => (times, EVEN),
        Axis::Frequency(frequencies) => (frequencies, LOGARITHMIC),
    };
    let [first, last] = [*places.first()?, *places.last()?];
    let [from, to] = part.map_or([first, last], |[from, to]| [from.max(first), to.min(last)]);
    if from >= to {
        return None;
    }
    let curve = cut(places, values, [from, to], scale)?;
    if curve.len() <= points {
        return Some(curve);
    }
    let stretches = (points.max(4) - 2) / 2;
    let start = scale(from);
    let per_stretch = (scale(to) - start) / stretches as f64;
    let mut found: Vec<Option<[[f64; 2]; 2]>> = vec![None; stretches];
    for point in &curve[1..curve.len() - 1] {
        let stretch = ((scale(point[0]) - start) / per_stretch) as usize;
        let [lowest, highest] = found[stretch.min(stretches - 1)].get_or_insert([*point; 2]);
        if point[1] < lowest[1] {
            *lowest = *point;
        }
        if point[1] > highest[1] {
            *highest = *point;
        }
    }
    let mut thinned = vec![curve[0]];
    for [lowest, highest] in found.into_iter().flatten() {
        let [earlier, later] = if lowest[0] <= highest[0] { [lowest, highest] } else { [highest, lowest] };
        thinned.push(earlier);
        if later[0] > earlier[0] {
            thinned.push(later);
        }
    }
    thinned.push(curve[curve.len() - 1]);
    Some(thinned)
}
