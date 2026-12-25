use allsmith_electronics_model::{Bounds, Point};

use crate::{ground::Ground, strips::surface};

/// How much of a rectangle nobody may use, from sums over small squares.
pub struct Map {
    origin: Point,
    cell: i64,
    columns: i64,
    rows: i64,
    /// Of all squares to the left and below, on the front and on the back.
    sums: [Vec<i32>; 2],
}

const FINEST: i64 = 250_000;
const MOST_CELLS: i64 = 400;

impl Map {
    pub fn new(ground: &Ground) -> Self {
        let Bounds { min: origin, .. } = ground.bounds;
        let [width, height] = [ground.bounds.width(), ground.bounds.height()];
        let cell = FINEST.max(width.max(height) / MOST_CELLS + 1);
        let mut map =
            Self { origin, cell, columns: width / cell + 1, rows: height / cell + 1, sums: Default::default() };
        map.sums = ground.rooms.each_ref().map(|rooms| map.sums_of(ground.walls.iter().chain(rooms)));
        map
    }

    fn sums_of<'a>(&self, taken: impl Iterator<Item = &'a Bounds>) -> Vec<i32> {
        let wide = self.columns as usize + 1;
        let mut sums = vec![0; wide * (self.rows as usize + 1)];
        for bounds in taken {
            // Squares whose middle is taken.
            let first = |value: i64, most: i64| ((value + self.cell / 2).div_euclid(self.cell)).clamp(0, most) as usize;
            let [min, max] = [bounds.min - self.origin, bounds.max - self.origin];
            let columns = first(min.x, self.columns)..first(max.x, self.columns);
            for row in first(min.y, self.rows)..first(max.y, self.rows) {
                let start = (row + 1) * wide + 1;
                sums[start + columns.start..start + columns.end].fill(1);
            }
        }
        for row in 1..=self.rows as usize {
            for column in 1..wide {
                let at = row * wide + column;
                sums[at] += sums[at - 1] + sums[at - wide] - sums[at - wide - 1];
            }
        }
        sums
    }

    /// In square millimetres. Everything beyond the board counts as taken.
    pub fn taken(&self, side: usize, bounds: Bounds) -> f64 {
        let cells = |value: i64, most: i64| (value as f64 / self.cell as f64).clamp(0.0, most as f64);
        let [min, max] = [bounds.min - self.origin, bounds.max - self.origin];
        let [left, right] = [cells(min.x, self.columns), cells(max.x, self.columns)];
        let [low, high] = [cells(min.y, self.rows), cells(max.y, self.rows)];
        let inside = (right - left) * (high - low) * (self.cell as f64 / 1e6) * (self.cell as f64 / 1e6);
        if inside <= 0.0 {
            return surface(bounds);
        }
        let [left, low] = [left, low].map(|value| value.floor() as usize);
        let [right, high] = [right, high].map(|value| value.ceil() as usize);
        let wide = self.columns as usize + 1;
        let sum = |column: usize, row: usize| self.sums[side][row * wide + column];
        let taken = sum(right, high) - sum(left, high) - sum(right, low) + sum(left, low);
        surface(bounds) - inside * (1.0 - f64::from(taken) / ((right - left) * (high - low)) as f64)
    }
}
