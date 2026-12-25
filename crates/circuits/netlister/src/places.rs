use allsmith_electronics_model::{Bounds, Point};

use crate::runs::Run;

/// Finds the places on a line without looking at all of them.
///
/// A balanced tree within one list: the place in the middle parts the others by x, those in the middle of the two
/// halves part them by y, and so on.
pub struct Places(Vec<(Point, usize)>);

impl Places {
    pub fn new(mut places: Vec<(Point, usize)>) -> Self {
        arrange(&mut places, true);
        Self(places)
    }

    pub fn on(&self, run: &Run, found: &mut impl FnMut(Point, usize)) {
        search(&self.0, true, run.bounds(), run, found);
    }
}

fn arrange(places: &mut [(Point, usize)], by_x: bool) {
    if places.len() < 2 {
        return;
    }
    let middle = places.len() / 2;
    places.select_nth_unstable_by_key(middle, |(point, _)| if by_x { point.x } else { point.y });
    let (before, after) = places.split_at_mut(middle);
    arrange(before, !by_x);
    arrange(&mut after[1..], !by_x);
}

/// `window` holds everything of the run that can still lie among these places.
fn search(places: &[(Point, usize)], by_x: bool, window: Bounds, run: &Run, found: &mut impl FnMut(Point, usize)) {
    let middle = places.len() / 2;
    let Some((point, index)) = places.get(middle).copied() else { return };
    if window.width() < 0 || window.height() < 0 || !run.passes(&window) {
        return;
    }
    if run.holds(point) {
        found(point, index);
    }
    let (mut before, mut after) = (window, window);
    if by_x {
        before.max.x = before.max.x.min(point.x);
        after.min.x = after.min.x.max(point.x);
    } else {
        before.max.y = before.max.y.min(point.y);
        after.min.y = after.min.y.max(point.y);
    }
    search(&places[..middle], !by_x, before, run, found);
    search(&places[middle + 1..], !by_x, after, run, found);
}
