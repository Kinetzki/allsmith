//! Tells how much work it is to cut outlines, before anybody begins with it.

use allsmith_electronics_model::Point;
use rstar::{RTree, primitives::Rectangle};

/// How many pairs of the lines that outlines consist of could cross, because the boxes around them overlap. It stops at
/// `most`. Pairs of whole outlines would say too little: two round ones can cross at each of their lines.
pub fn count<'a>(most: usize, outlines: impl Iterator<Item = &'a Vec<Point>>) -> usize {
    let lines = outlines.flat_map(|outline| outline.iter().zip(outline.iter().cycle().skip(1)));
    // The library has lines as well, but they work out the box around them again for every comparison.
    let boxes = lines.map(|(from, to)| Rectangle::from_corners([from.x, from.y], [to.x, to.y]));
    let boxes = RTree::bulk_load(boxes.collect());
    // Each pair comes up twice, and each line also with itself and with its two neighbours.
    let without_pairs = 3 * boxes.size();
    let found = boxes.intersection_candidates_with_other_tree(&boxes).take(without_pairs + 2 * most).count();
    found.saturating_sub(without_pairs) / 2
}

#[cfg(test)]
mod tests {
    use std::f64::consts::TAU;

    use super::*;

    #[test]
    fn two_circles_can_cross_at_each_of_their_lines() {
        let circle = |turn: f64| -> Vec<Point> {
            let angles = (0..100).map(|corner| (f64::from(corner) + turn) * TAU / 100.0);
            angles.map(|angle| Point::nm((1e6 * angle.cos()) as i64, (1e6 * angle.sin()) as i64)).collect()
        };
        let crossings = 200;
        assert!(count(1_000, [circle(0.0), circle(0.5)].iter()) >= crossings);
        assert_eq!(count(50, [circle(0.0), circle(0.5)].iter()), 50);
        assert_eq!(count(1_000, [circle(0.0)].iter()), 0, "neighbours only touch");
    }
}
