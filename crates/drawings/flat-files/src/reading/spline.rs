//! Splines, which become lines.

use super::{NotRead, drawn::Drawn, placed::Placed, shape::Entity};
use crate::{
    WITHIN,
    curve::{Piece, Point, distance, way},
};

/// The programs that write splines go up to 10 or 11.
const HIGHEST_DEGREE: usize = 11;

/// A point times its weight, and the weight.
type Weighted = [f64; 3];

pub struct Spline {
    degree: usize,
    knots: Vec<f64>,
    corners: Vec<Weighted>,
}

impl Spline {
    /// None if the file does not have what it takes to draw it, such as when it names only points on the way.
    pub fn of(entity: &Entity) -> Result<Option<Self>, NotRead> {
        let degree = usize::try_from(entity.integer(71)).unwrap_or(0);
        let knots = entity.numbers(40)?;
        let corners = entity.points(10)?;
        let mut weights = entity.numbers(41)?;
        if weights.is_empty() {
            weights = vec![1.0; corners.len()];
        }
        let fits = (1..=HIGHEST_DEGREE).contains(&degree)
            && corners.len() > degree
            && weights.len() == corners.len()
            && knots.len() == corners.len() + degree + 1
            && knots.is_sorted()
            && weights.iter().all(|weight| *weight > 0.0);
        let corners = corners.iter().zip(weights).map(|([x, y], weight)| [x * weight, y * weight, weight]);
        Ok(fits.then(|| Self { degree, knots, corners: corners.collect() }))
    }

    pub fn draw(&self, placed: &Placed, into: &mut Drawn) -> Result<(), NotRead> {
        let corners: Vec<Weighted> = self.corners.iter().map(|corner| weighted(corner, placed)).collect();
        for span in self.degree..corners.len() {
            let [from, to] = [self.knots[span], self.knots[span + 1]];
            if from < to {
                let arch = (0..=self.degree).map(|index| self.polar(&corners, span, [from, to], index));
                draw(arch.collect(), into)?;
            }
        }
        Ok(())
    }

    /// The corner `index` of the Bézier curve that is the spline between two knots.
    ///
    /// It is de Boor's algorithm, only that the last `index` steps are for the end and the others for the start.
    fn polar(&self, corners: &[Weighted], span: usize, [from, to]: [f64; 2], index: usize) -> Weighted {
        let degree = self.degree;
        let mut points = corners[span - degree..=span].to_vec();
        for round in 1..=degree {
            let at = if round > degree - index { to } else { from };
            for place in (round..=degree).rev() {
                let low = self.knots[span - degree + place];
                let high = self.knots[span + 1 + place - round];
                let share = (at - low) / (high - low);
                points[place] = between(points[place - 1], points[place], share);
            }
        }
        points[degree]
    }
}

fn weighted([x, y, weight]: &Weighted, placed: &Placed) -> Weighted {
    let [x, y] = placed.point([x / weight, y / weight]);
    [x * weight, y * weight, *weight]
}

fn between(a: Weighted, b: Weighted, share: f64) -> Weighted {
    [0, 1, 2].map(|axis| a[axis] + (b[axis] - a[axis]) * share)
}

fn point([x, y, weight]: Weighted) -> Point {
    [x / weight, y / weight]
}

/// Halves a Bézier curve until each piece is a line. A curve is never outside of its corners.
fn draw(arch: Vec<Weighted>, into: &mut Drawn) -> Result<(), NotRead> {
    /// As often as a number can be halved until nothing is left of its places after the point.
    const MOST_HALVES: usize = 50;
    let mut rest = vec![(arch, 0)];
    while let Some((arch, halves)) = rest.pop() {
        let (start, end) = (point(arch[0]), point(arch[arch.len() - 1]));
        let is_flat = arch.iter().all(|corner| from_line(point(*corner), start, end) <= WITHIN);
        if is_flat || halves == MOST_HALVES {
            into.piece(Piece::line(start, end))?;
            continue;
        }
        let (first, second) = halved(arch);
        rest.push((second, halves + 1));
        rest.push((first, halves + 1));
    }
    Ok(())
}

fn halved(mut arch: Vec<Weighted>) -> (Vec<Weighted>, Vec<Weighted>) {
    let mut first = vec![arch[0]];
    let mut second = vec![arch[arch.len() - 1]];
    while arch.len() > 1 {
        arch = arch.windows(2).map(|pair| between(pair[0], pair[1], 0.5)).collect();
        first.push(arch[0]);
        second.push(arch[arch.len() - 1]);
    }
    second.reverse();
    (first, second)
}

/// How far a point is from the line between two others, not from what lies beyond its ends.
fn from_line(at: Point, start: Point, end: Point) -> f64 {
    let ([x, y], [to_x, to_y]) = (way(start, end), way(start, at));
    let length = x * x + y * y;
    if length == 0.0 {
        return distance(at, start);
    }
    let share = ((to_x * x + to_y * y) / length).clamp(0.0, 1.0);
    distance(at, [start[0] + x * share, start[1] + y * share])
}
