//! The ways in which a shape can stand on a board without leaning.

use std::array;

use allsmith_electronics_model::{Angle, Axis, Turn};

const TURNS: [Turn; 4] = [Turn::None, Turn::Quarter, Turn::Half, Turn::ThreeQuarters];
const AXES: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
/// From here on an axis counts as upright.
const UPRIGHT: f64 = 1.0 - 1e-9;

/// Turns about x, y and z, counted and joined as KiCad does.
#[derive(Debug, Clone, Copy)]
pub struct Stance {
    pub rotation: [Angle; 3],
    /// Where the x, y and z of the shape point to.
    axes: [[f64; 3]; 3],
}

impl Stance {
    /// All 24 of them, those with the fewest turns first.
    pub fn all() -> Vec<Self> {
        let with = |x: Turn, y: Turn| TURNS.map(|z| [x, y, z]);
        let mut rotations: Vec<[Turn; 3]> =
            TURNS.iter().flat_map(|x| TURNS.iter().flat_map(|y| with(*x, *y))).collect();
        rotations.sort_by_key(effort);
        let mut all: Vec<Self> = Vec::with_capacity(24);
        for stance in rotations.into_iter().map(|turns| Self::of(turns.map(Angle::from))) {
            if all.iter().all(|other| other.axes != stance.axes) {
                all.push(stance);
            }
        }
        all
    }

    pub fn of(rotation: [Angle; 3]) -> Self {
        Self { rotation, axes: AXES.map(|axis| turned(axis, rotation)) }
    }

    /// A quarter further about an axis of the footprint, against the clock.
    pub fn further(&self, about: Axis) -> Self {
        let turned = |[x, y, z]: [f64; 3]| match about {
            Axis::X => [x, -z, y],
            Axis::Y => [z, y, -x],
            Axis::Z => [-y, x, z],
        };
        let axes = self.axes.map(turned);
        let known = Self::all().into_iter().find(|stance| stance.axes == axes);
        known.unwrap_or_else(|| Self::of(rotation_to(axes)))
    }

    /// How it looks once the board has been turned over, about its y axis.
    pub fn turned_over(&self) -> Self {
        Self { axes: self.axes.map(|[x, y, z]| [-x, y, -z]), ..*self }
    }

    pub fn point(&self, at: [f64; 3]) -> [f64; 3] {
        array::from_fn(|axis| self.axes[0][axis] * at[0] + self.axes[1][axis] * at[1] + self.axes[2][axis] * at[2])
    }

    /// How many quarter turns against the clock make the other one stand like this. `None` if another side of it is up.
    pub fn quarters_from(&self, other: &Self) -> Option<usize> {
        let turned = |[x, y, z]: [f64; 3], quarters: usize| {
            let [x, y] = quarter_turns([x, y], quarters);
            [x, y, z]
        };
        (0..4).find(|quarters| other.axes.map(|axis| turned(axis, *quarters)) == self.axes)
    }
}

/// Against the clock, about the origin.
pub fn quarter_turns([x, y]: [f64; 2], count: usize) -> [f64; 2] {
    match count % 4 {
        0 => [x, y],
        1 => [-y, x],
        2 => [-x, -y],
        _ => [y, -x],
    }
}

/// About how many axes it turns, and how far.
fn effort(turns: &[Turn; 3]) -> (usize, usize) {
    let quarters = turns.map(|turn| match turn {
        Turn::None => 0,
        Turn::Quarter | Turn::ThreeQuarters => 1,
        Turn::Half => 2,
    });
    (quarters.iter().filter(|quarters| **quarters > 0).count(), quarters.iter().sum())
}

/// The turns that bring the x, y and z of a shape there.
fn rotation_to([x, y, z]: [[f64; 3]; 3]) -> [Angle; 3] {
    let about_y = (-x[2]).clamp(-1.0, 1.0).asin();
    // Once x is upright, turning about x and about z is the same, and one of them is enough.
    let (about_x, about_z) = match x[2].abs() < UPRIGHT {
        true => (y[2].atan2(z[2]), x[1].atan2(x[0])),
        false => (0.0, (-y[0]).atan2(y[1])),
    };
    [about_x, about_y, about_z].map(|turn| -Angle::try_from(turn.to_degrees()).unwrap_or_default())
}

/// First about x, then about y, then about z, and each time clockwise, as in `STEP_PCB_MODEL::getModelLocation` of KiCad.
fn turned([x, y, z]: [f64; 3], rotation: [Angle; 3]) -> [f64; 3] {
    let [about_x, about_y, about_z] = rotation.map(|angle| (-angle).direction());
    let turn = |[u, v]: [f64; 2], [cos, sin]: [f64; 2]| [cos * u - sin * v, sin * u + cos * v];
    let [y, z] = turn([y, z], about_x);
    let [z, x] = turn([z, x], about_y);
    let [x, y] = turn([x, y], about_z);
    [x, y, z]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_way_to_stand_is_there_once() {
        let all = Stance::all();
        assert_eq!(all.len(), 24);
        assert_eq!(all[0].rotation, [Angle::ZERO; 3]);
        let ways: Vec<[[f64; 3]; 3]> = all.iter().map(|stance| stance.axes).collect();
        for (index, [x, y, z]) in ways.iter().enumerate() {
            let across = [x[1] * y[2] - x[2] * y[1], x[2] * y[0] - x[0] * y[2], x[0] * y[1] - x[1] * y[0]];
            assert_eq!(across, *z, "the shape is not mirrored");
            assert!(!ways[..index].contains(&ways[index]));
        }
    }

    #[test]
    fn four_quarters_about_an_axis_lead_back() {
        let odd = [[0, 0, 45], [30, 0, 0], [20, 50, 70], [0, 90, 15]].map(|turns| turns.map(Angle::from_degrees));
        for stance in Stance::all().into_iter().chain(odd.map(Stance::of)) {
            for (about, axis) in [Axis::X, Axis::Y, Axis::Z].into_iter().zip(AXES) {
                let along = |one: &Stance, at: [f64; 3]| (0..3).map(|side| one.point(at)[side] * axis[side]).sum::<f64>();
                let turned = stance.further(about);
                for at in AXES {
                    assert!((along(&stance, at) - along(&turned, at)).abs() < 1e-6, "{stance:?} about {about:?}");
                }
                let back = turned.further(about).further(about).further(about);
                for at in AXES {
                    let (one, other) = (stance.point(at), back.point(at));
                    assert!((0..3).all(|side| (one[side] - other[side]).abs() < 1e-6), "{stance:?} about {about:?}");
                }
                assert_ne!(turned.rotation, stance.rotation);
            }
        }
    }

    #[test]
    fn a_quarter_about_an_axis_goes_against_the_clock() {
        let start = Stance::of([Angle::ZERO; 3]);
        assert_eq!(start.further(Axis::X).point([0.0, 1.0, 0.0]), [0.0, 0.0, 1.0]);
        assert_eq!(start.further(Axis::Y).point([0.0, 0.0, 1.0]), [1.0, 0.0, 0.0]);
        assert_eq!(start.further(Axis::Z).point([1.0, 0.0, 0.0]), [0.0, 1.0, 0.0]);
        // The one with the fewest turns.
        let half = start.further(Axis::Y).further(Axis::Y);
        assert_eq!(half.rotation, [0, 180, 0].map(Angle::from_degrees));
    }
}
