//! Where things on a page go. KiCad counts in steps of 100 nm there, and what meets here has to meet there.

use std::collections::{BTreeMap, BTreeSet};

use allsmith_electronics_model::Point;

use crate::write::grid::Grid;

#[derive(Default)]
pub(super) struct Places {
    /// For every place where something ends.
    written: BTreeMap<Point, Point>,
    /// Between pins that end at one place here and at several there.
    gaps: Vec<[Point; 2]>,
}

impl Places {
    /// The end of a pin, which goes where its symbol goes. All pins have to come first.
    pub fn add_pin(&mut self, at: Point, written: Point) {
        let first = *self.written.entry(at).or_insert(written);
        if first != written {
            self.gaps.push([first, written]);
        }
    }

    /// The place for anything else that ends here.
    pub fn add(&mut self, at: Point) -> Point {
        *self.written.entry(at).or_insert_with(|| rounded(at))
    }

    /// The same without anything that ends there.
    pub fn of(&self, at: Point) -> Point {
        self.written.get(&at).copied().unwrap_or_else(|| rounded(at))
    }

    pub fn gaps(&self) -> &[[Point; 2]] {
        &self.gaps
    }

    pub fn all(&self) -> Vec<Point> {
        self.written.keys().copied().collect()
    }

    /// How many are not exactly where they were.
    pub fn moved(&self) -> usize {
        self.written.iter().filter(|(at, written)| at != written).count()
    }

    /// How many fall together with another one.
    pub fn too_close(&self) -> usize {
        self.written.len() - self.written.values().collect::<BTreeSet<_>>().len()
    }
}

/// The nearest place that KiCad can hold.
pub(super) fn rounded(at: Point) -> Point {
    Grid::SYMBOL.place(at).0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t_kicad_05_what_meets_a_pin_goes_where_the_pin_goes() {
        let mut places = Places::default();
        let (at, other) = (Point::nm(1_050, 2_049), Point::nm(5_000, -51));
        places.add_pin(at, Point::nm(1_000, 2_100));
        assert_eq!(places.add(at), Point::nm(1_000, 2_100));
        assert_eq!(places.of(at), Point::nm(1_000, 2_100));
        assert_eq!(places.add(other), Point::nm(5_000, -100));
        assert_eq!(places.of(Point::nm(149, 150)), Point::nm(100, 200));
        assert_eq!((places.gaps().len(), places.moved(), places.too_close()), (0, 2, 0));

        places.add_pin(at, Point::nm(1_100, 2_100));
        assert_eq!(places.gaps(), [[Point::nm(1_000, 2_100), Point::nm(1_100, 2_100)]]);
        places.add(Point::nm(5_000, -140));
        assert_eq!(places.too_close(), 1);
    }
}
