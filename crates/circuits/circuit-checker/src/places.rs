use allsmith_electronics_model::{Bounds, Point};

/// Finds the places on a line without looking at all of them.
///
/// A balanced tree within one list: the place in the middle parts the others by x, those in the middle of the two
/// halves part them by y, and so on.
pub struct Places(Vec<Point>);

impl Places {
    pub fn new(mut places: Vec<Point>) -> Self {
        arrange(&mut places, true);
        Self(places)
    }

    /// `from` has to be the left end.
    pub fn between(&self, from: Point, to: Point, found: &mut impl FnMut(Point)) {
        let (low, high) = (from.y.min(to.y), from.y.max(to.y));
        let bounds = Bounds { min: Point::nm(from.x, low), max: Point::nm(to.x, high) };
        search(&self.0, true, bounds, (from, to), found);
    }
}

fn arrange(places: &mut [Point], by_x: bool) {
    if places.len() < 2 {
        return;
    }
    let middle = places.len() / 2;
    places.select_nth_unstable_by_key(middle, |place| if by_x { place.x } else { place.y });
    let (before, after) = places.split_at_mut(middle);
    arrange(before, !by_x);
    arrange(&mut after[1..], !by_x);
}

/// `window` is the part of the bounds of the line in which these places lie.
fn search(places: &[Point], by_x: bool, window: Bounds, line: (Point, Point), found: &mut impl FnMut(Point)) {
    let middle = places.len() / 2;
    let Some(at) = places.get(middle).copied() else { return };
    if window.width() < 0 || window.height() < 0 || !passes(line, &window) {
        return;
    }
    if window.contains(at) && side(line, at) == 0 {
        found(at);
    }
    let (mut before, mut after) = (window, window);
    if by_x {
        before.max.x = before.max.x.min(at.x);
        after.min.x = after.min.x.max(at.x);
    } else {
        before.max.y = before.max.y.min(at.y);
        after.min.y = after.min.y.max(at.y);
    }
    search(&places[..middle], !by_x, before, line, found);
    search(&places[middle + 1..], !by_x, after, line, found);
}

fn passes(line: (Point, Point), window: &Bounds) -> bool {
    let rises = line.1.y >= line.0.y;
    let (above, below) = if rises { (window.min.x, window.max.x) } else { (window.max.x, window.min.x) };
    side(line, Point::nm(above, window.max.y)) >= 0 && side(line, Point::nm(below, window.min.y)) <= 0
}

/// Above 0 on the left of the line, 0 on it.
fn side((from, to): (Point, Point), at: Point) -> i128 {
    cross(to - from, at - from)
}

pub fn cross(a: Point, b: Point) -> i128 {
    i128::from(a.x) * i128::from(b.y) - i128::from(a.y) * i128::from(b.x)
}
