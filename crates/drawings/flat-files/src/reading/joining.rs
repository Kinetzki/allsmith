//! Closes small gaps between ends, and drops what is drawn twice.

use std::{
    collections::{HashMap, HashSet},
    f64::consts::PI,
};

use super::drawn::{Drawn, Stroke};
use crate::{
    Curve, SAME_CORNER,
    curve::{Piece, Point, distance},
};

/// A gap below this comes from the places that the file has after the point.
const GAP: f64 = 1e-3;
/// Two arcs between the same corners, or two circles, that are this close to each other are one.
const SAME_CURVE: f64 = 0.01;

/// Also says how many ends had a gap.
pub fn join(drawn: &Drawn) -> (Vec<Curve>, usize) {
    let mut corners = Corners::default();
    let mut ends = vec![[0; 2]; drawn.strokes.len()];
    // A line that turns a little is still a line. So corners are where arcs end, and lines go there.
    for are_arcs in [true, false] {
        for (stroke, ends) in drawn.strokes.iter().zip(&mut ends) {
            if let Stroke::Piece(piece) = stroke
                && (piece.height() > GAP) == are_arcs
            {
                *ends = [corners.at(piece.start), corners.at(piece.end)];
            }
        }
    }
    let (mut arcs, mut circles) = (HashSet::new(), HashSet::new());
    let mut curves = Vec::new();
    for (stroke, [start, end]) in drawn.strokes.iter().zip(ends) {
        let (center, radius) = match *stroke {
            Stroke::Piece(Piece { bulge, .. }) if start != end => {
                let piece = Piece { start: corners.places[start], end: corners.places[end], bulge };
                let side = if (start < end) == (bulge > 0.0) { 1.0 } else { -1.0 };
                let between = [start.min(end), start.max(end)].map(|corner| corner as i64);
                if is_new(&mut arcs, between, [piece.height() * side]) {
                    curves.push(curve(piece));
                }
                continue;
            }
            // An arc that comes back to where it began is a circle. Anything else is too short to be seen.
            Stroke::Piece(piece) if piece.turn().abs() > PI => {
                let center = piece.center();
                (center, distance(center, piece.start))
            }
            Stroke::Piece(_) => continue,
            Stroke::Circle { center, radius } => (center, radius),
        };
        if radius > SAME_CORNER && is_new(&mut circles, [], [center[0], center[1], radius]) {
            curves.push(Curve::Circle { center: center.map(rounded), radius: rounded(radius) });
        }
    }
    (curves, corners.gaps)
}

fn curve(piece: Piece) -> Curve {
    let Piece { start, end, bulge } = piece;
    if piece.height() <= GAP {
        return Curve::Line { start, end };
    }
    let center = piece.center().map(rounded);
    if bulge > 0.0 { Curve::Arc { center, start, end } } else { Curve::Arc { center, start: end, end: start } }
}

/// To a millionth of a millimetre, so that 25.4 mm do not become 25.400000000000002. Adding zero turns -0 into 0.
fn rounded(number: f64) -> f64 {
    (number * 1e6).round() / 1e6 + 0.0
}

/// Whether nothing with nearly the same numbers was there before.
fn is_new<const K: usize, const N: usize>(
    known: &mut HashSet<([i64; K], [i64; N])>,
    key: [i64; K],
    numbers: [f64; N],
) -> bool {
    let cell = numbers.map(|number| (number / SAME_CURVE).floor() as i64);
    !around(cell).any(|cell| known.contains(&(key, cell))) && known.insert((key, cell))
}

/// A cell and all that touch it.
fn around<const N: usize>(cell: [i64; N]) -> impl Iterator<Item = [i64; N]> {
    (0..3_i64.pow(N as u32)).map(move |number| {
        let mut rest = number;
        cell.map(|place| {
            let aside = rest % 3 - 1;
            rest /= 3;
            place + aside
        })
    })
}

#[derive(Default)]
struct Corners {
    places: Vec<Point>,
    by_cell: HashMap<[i64; 2], Vec<usize>>,
    gaps: usize,
}

impl Corners {
    /// The nearest corner, or a new one if none is close enough.
    fn at(&mut self, end: Point) -> usize {
        let end = end.map(rounded);
        let cell = end.map(|number| (number / SAME_CORNER).floor() as i64);
        let near = around(cell).filter_map(|cell| self.by_cell.get(&cell)).flatten();
        let near = near.map(|corner| (*corner, distance(self.places[*corner], end)));
        // Without the addition, two ends 0.02 mm apart would be too far from each other by a rounding error.
        let near = near.filter(|(_, away)| *away <= SAME_CORNER + 1e-9);
        if let Some((corner, away)) = near.min_by(|(_, a), (_, b)| a.total_cmp(b)) {
            self.gaps += usize::from(away > GAP);
            return corner;
        }
        self.places.push(end);
        self.by_cell.entry(cell).or_default().push(self.places.len() - 1);
        self.places.len() - 1
    }
}
