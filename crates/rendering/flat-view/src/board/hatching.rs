//! Lines at 45° across what an outline goes around.

use std::collections::BTreeSet;

use allsmith_electronics_model::{Patch, Point};

/// How often the sides of a ring cross lines of the hatching. Every line of it takes two of them.
pub fn crossings(ring: &[Point], spacing: i64) -> i64 {
    sides(ring).map(|(from, to)| (across(to) - across(from)).abs() / spacing).sum()
}

/// The first ring is the outline, the others are cut out of it. The lines rise to the right and have the same places
/// everywhere, so that those of neighbours go on from each other.
pub fn lines(rings: &[Vec<Point>], spacing: i64) -> Vec<Patch> {
    let mut crossings = Vec::new();
    for (ring, corners) in rings.iter().enumerate() {
        for (from, to) in sides(corners) {
            let (start, end) = (across(from), across(to));
            // Of two sides that meet on a line, only one crosses it when both lie on different sides of it.
            for line in ceil(start.min(end), spacing)..ceil(start.max(end), spacing) {
                let part = (line * spacing - start) as f64 / (end - start) as f64;
                let x = from.x + (part * (to.x - from.x) as f64).round() as i64;
                crossings.push((line, x, ring));
            }
        }
    }
    crossings.sort_unstable();
    let mut inside = BTreeSet::new();
    let mut hatched = Vec::new();
    for pair in crossings.windows(2) {
        let [(line, from, ring), (next_line, to, _)] = [pair[0], pair[1]];
        if !inside.remove(&ring) {
            inside.insert(ring);
        }
        // Every ring is closed, so each line has left all of them at its last crossing.
        let is_inside = inside.iter().eq([&0]);
        if is_inside && line == next_line && from < to {
            let at = |x: i64| Point::nm(x, x - line * spacing);
            hatched.push(Patch::line(at(from), at(to), 0));
        }
    }
    hatched
}

fn sides(ring: &[Point]) -> impl Iterator<Item = (Point, Point)> {
    ring.iter().copied().zip(ring.iter().copied().cycle().skip(1))
}

/// The same for all points of a line that rises to the right.
fn across(point: Point) -> i64 {
    point.x - point.y
}

fn ceil(value: i64, spacing: i64) -> i64 {
    -(-value).div_euclid(spacing)
}
