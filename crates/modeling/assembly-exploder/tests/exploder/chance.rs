//! Random assemblies, always the same ones.

use allsmith_doc_model::Point3;

use crate::{
    assembly::{Joint, up},
    cuboids::Cuboid,
};

/// Always the same numbers for the same beginning (SplitMix64).
pub struct Dice(pub u64);

impl Dice {
    fn roll(&mut self, below: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (mixed ^ (mixed >> 31)) % below
    }

    fn between(&mut self, low: i32, high: i32) -> f64 {
        f64::from(low) + self.roll((high - low + 1) as u64) as f64
    }

    /// Two to twelve blocks that have fallen onto each other. One in three has a hole.
    pub fn blocks(&mut self) -> Vec<Vec<Cuboid>> {
        let mut stack = Vec::new();
        for _ in 0..self.roll(11) + 2 {
            let size = [0; 3].map(|_| self.between(5, 60));
            let at = [0; 2].map(|_| self.between(-40, 40));
            let mut block = Cuboid::new([0.0; 3], size).moved([at[0] - size[0] / 2.0, at[1] - size[1] / 2.0, 0.0]);
            let narrow = size[0].min(size[1]);
            if narrow >= 8.0 && self.roll(3) == 0 {
                block.hole = narrow * 0.3;
            }
            stack.push(fallen(&[block], &stack));
        }
        stack
    }

    /// The same with floors that have up to two walls, and with tables.
    pub fn angles(&mut self) -> Vec<Vec<Cuboid>> {
        let mut stack = Vec::new();
        for _ in 0..self.roll(9) + 2 {
            let [width, depth] = [0; 2].map(|_| self.between(12, 60));
            let at = [0; 2].map(|_| self.between(-40, 40));
            let thick = self.between(3, 8);
            let height = thick + self.between(6, 40);
            let floor = |from: f64| Cuboid::new([0.0, 0.0, from], [width, depth, from + thick]);
            let wall = |x: f64, from: f64| Cuboid::new([x, 0.0, from], [x + thick, depth, from + height - thick]);
            let part = match self.roll(5) {
                0 => vec![floor(0.0)],
                1 => vec![floor(0.0), wall(0.0, thick)],
                2 => vec![floor(0.0), wall(0.0, thick), wall(width - thick, thick)],
                3 => vec![floor(0.0), wall((width - thick) / 2.0, thick)],
                _ => vec![floor(height - thick), wall(0.0, 0.0), wall(width - thick, 0.0)],
            };
            let part: Vec<Cuboid> =
                part.iter().map(|cuboid| cuboid.moved([at[0] - width / 2.0, at[1] - depth / 2.0, 0.0])).collect();
            stack.push(fallen(&part, &stack));
        }
        stack
    }

    /// Most parts are joined to one of those before them, along one of the axes.
    pub fn joints(&mut self, parts: usize, axes: &[Option<Point3>]) -> Vec<Joint> {
        let joint = |child: usize| {
            let (parent, axis) = (self.roll(child as u64) as usize, self.roll(axes.len() as u64) as usize);
            (self.roll(10) < 7).then_some((parent, child, axes[axis]))
        };
        (1..parts).filter_map(joint).collect()
    }
}

/// A part on those that are there already, or on the ground.
fn fallen(part: &[Cuboid], stack: &[Vec<Cuboid>]) -> Vec<Cuboid> {
    let until_it_lies = |cuboid: &Cuboid| {
        let is_below =
            |other: &&Cuboid| (0..2).all(|at| other.low[at] < cuboid.high[at] && other.high[at] > cuboid.low[at]);
        stack.iter().flatten().filter(is_below).map(|other| other.high[2]).fold(0.0, f64::max) - cuboid.low[2]
    };
    let by = part.iter().map(until_it_lies).fold(f64::NEG_INFINITY, f64::max);
    part.iter().map(|cuboid| cuboid.moved(up(by))).collect()
}
