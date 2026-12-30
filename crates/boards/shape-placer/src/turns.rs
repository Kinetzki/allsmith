//! The ways in which a shape can stand on a board without leaning.

use std::array;

use allsmith_electronics_model::{Angle, Turn};

const TURNS: [Turn; 4] = [Turn::None, Turn::Quarter, Turn::Half, Turn::ThreeQuarters];
const AXES: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// Quarter turns about x, y and z, counted and joined as KiCad does.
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
        for stance in rotations.into_iter().map(Self::new) {
            if all.iter().all(|other| other.axes != stance.axes) {
                all.push(stance);
            }
        }
        all
    }

    fn new(turns: [Turn; 3]) -> Self {
        let rotation = turns.map(Angle::from);
        Self { rotation, axes: AXES.map(|axis| turned(axis, rotation)) }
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
}
