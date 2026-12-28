//! The lowest and the highest point of a part on parallel lines along Z.

use std::ops::Range;

use glam::{DVec2, DVec3};

use crate::{
    scale::Scale,
    seen::{Seen, Triangle},
    space::Bounds,
};

/// Across the narrow side of a part.
const LINES: f64 = 40.0;
/// Along the other side, for parts that are long and thin.
const MOST_LINES: f64 = 160.0;
/// Lines that run along the side of a triangle still meet it.
const ON_THE_SIDE: f64 = 1e-6;

/// Parallel lines, at equal distances along X and along Y.
#[derive(Clone, Copy)]
pub struct Raster {
    start: DVec2,
    distance: DVec2,
    count: [usize; 2],
}

impl Raster {
    /// Through all of a box, but not along its sides. What is narrower than the distance is met in its middle.
    pub fn fine(bounds: &Bounds, scale: Scale) -> Self {
        const INSET: f64 = 0.37;
        let width = bounds.size().truncate();
        let distance = (width.min_element() / LINES).max(width.max_element() / MOST_LINES).max(scale.finest());
        let start = bounds.low.truncate() + (width / 2.0).min(DVec2::splat(INSET * distance));
        let count = (width / distance).to_array().map(|lines| lines as usize + 1);
        Self { start, distance: DVec2::splat(distance), count }
    }

    /// From one side of a box to the other, and just inside of both, where thin walls are.
    pub fn coarse(bounds: &Bounds, scale: Scale) -> Self {
        let width = bounds.size().truncate();
        let inset = (width / 2.0).min(DVec2::splat(scale.finest() / 2.0));
        let steps = (width / scale.coarse()).ceil().max(DVec2::ONE);
        let count = steps.to_array().map(|steps| steps as usize + 1);
        Self { start: bounds.low.truncate() + inset, distance: (width - 2.0 * inset) / steps, count }
    }

    fn moved(&self, by: DVec2) -> Self {
        Self { start: self.start + by, ..*self }
    }

    pub fn lines(&self) -> Range<usize> {
        0..self.count[0] * self.count[1]
    }

    /// The line at one place along an axis and at another one across it.
    pub fn line(&self, axis: usize, along: usize, across: usize) -> usize {
        let [column, row] = if axis == 0 { [along, across] } else { [across, along] };
        column * self.count[1] + row
    }

    /// The places of the lines from one point of an axis to another.
    pub fn between(&self, axis: usize, from: f64, to: f64) -> Range<usize> {
        let place = |at: f64| (at - self.start[axis]) / self.distance[axis];
        let end = (place(to).floor() + 1.0).clamp(0.0, self.count[axis] as f64);
        place(from).ceil().max(0.0) as usize..end as usize
    }

    pub fn nearest(&self, axis: usize, at: f64) -> usize {
        let place = ((at - self.start[axis]) / self.distance[axis]).round().max(0.0) as usize;
        place.min(self.count[axis] - 1)
    }

    fn at(&self, axis: usize, place: usize) -> f64 {
        self.start[axis] + self.distance[axis] * place as f64
    }
}

/// The lowest and the highest point at which each line meets a part. Both are infinite where it meets nothing.
pub struct Crossings {
    pub low: Vec<f32>,
    pub high: Vec<f32>,
}

impl Crossings {
    /// Of a part that has gone `by`.
    pub fn of(part: &Seen, by: DVec3, raster: &Raster) -> Self {
        // Moving the lines the other way comes to the same.
        let raster = raster.moved(-by.truncate());
        let lines = raster.lines().len();
        let mut crossings = Self { low: vec![f32::INFINITY; lines], high: vec![f32::NEG_INFINITY; lines] };
        let last = [0, 1].map(|axis| raster.at(axis, raster.count[axis] - 1));
        for (triangle, outline) in part.triangles.iter().zip(&part.outlines) {
            let [x, y] = outline.map(|span| span.map(f64::from));
            if x[1] < raster.start.x || x[0] > last[0] || y[1] < raster.start.y || y[0] > last[1] {
                continue;
            }
            let (columns, rows) = (raster.between(0, x[0], x[1]), raster.between(1, y[0], y[1]));
            let Some(plane) = Plane::through(triangle) else { continue };
            for column in columns {
                let x = raster.at(0, column);
                for row in rows.clone() {
                    let Some(height) = plane.height_at(x, raster.at(1, row)) else { continue };
                    let line = raster.line(0, column, row);
                    crossings.low[line] = crossings.low[line].min(height);
                    crossings.high[line] = crossings.high[line].max(height);
                }
            }
        }
        let height = by.z as f32;
        crossings.low.iter_mut().chain(&mut crossings.high).for_each(|at| *at += height);
        crossings
    }

    pub fn is_met(&self, line: usize) -> bool {
        self.low[line].is_finite()
    }

    /// As if every line also met what the `by` lines on each side of it meet.
    pub fn widened(&self, raster: &Raster, by: usize) -> Self {
        Self { low: spread(&self.low, raster, by, f32::min), high: spread(&self.high, raster, by, f32::max) }
    }
}

fn spread(values: &[f32], raster: &Raster, by: usize, choose: fn(f32, f32) -> f32) -> Vec<f32> {
    let [columns, rows] = raster.count;
    let around = |at: usize, count: usize| at.saturating_sub(by)..(at + by + 1).min(count);
    let mut across = values.to_vec();
    for (line, value) in across.iter_mut().enumerate() {
        let (column, row) = (line / rows, line % rows);
        *value = around(column, columns).fold(*value, |best, other| choose(best, values[other * rows + row]));
    }
    let mut all = across.clone();
    for (line, value) in all.iter_mut().enumerate() {
        let (column, row) = (line / rows, line % rows);
        *value = around(row, rows).fold(*value, |best, other| choose(best, across[column * rows + other]));
    }
    all
}

/// A triangle that lines can meet.
struct Plane {
    a: [f64; 3],
    b: [f64; 3],
    c: [f64; 3],
    area: f64,
}

impl Plane {
    fn through(triangle: &Triangle) -> Option<Self> {
        let [a, b, c] = triangle.map(|corner| corner.map(f64::from));
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
        (area != 0.0).then_some(Self { a, b, c, area })
    }

    fn height_at(&self, x: f64, y: f64) -> Option<f32> {
        let Self { a, b, c, area } = self;
        let of_b = ((x - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (y - a[1])) / area;
        let of_c = ((b[0] - a[0]) * (y - a[1]) - (x - a[0]) * (b[1] - a[1])) / area;
        let is_inside = of_b >= -ON_THE_SIDE && of_c >= -ON_THE_SIDE && of_b + of_c <= 1.0 + ON_THE_SIDE;
        is_inside.then(|| (a[2] + of_b * (b[2] - a[2]) + of_c * (c[2] - a[2])) as f32)
    }
}
