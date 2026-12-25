use std::collections::{BTreeMap, BTreeSet};

use allsmith_electronics_model::Point;

use super::{Shift, drawn::Drawn};
use crate::{
    field::Field,
    touch::{Line, What},
};

/// Wires that something holds where nothing else moves. They move only across themselves there: what holds them can
/// follow then without having to lead along them.
#[derive(Default)]
pub struct Sliding {
    pub lines: BTreeMap<usize, Line>,
    /// Where points on them go, if they do not go where everything else goes.
    pub points: BTreeMap<Point, Point>,
}

impl Sliding {
    /// `along` are those of the things in `moving` that nobody has asked for. `held` are the points at which something
    /// that stays touches things that move, with the latter.
    pub fn new(
        field: &Field,
        drawn: &Drawn,
        moving: &BTreeSet<usize>,
        along: &BTreeSet<usize>,
        held: &BTreeMap<Point, BTreeSet<usize>>,
        shift: &Shift,
    ) -> Self {
        let mut sliding = Self::default();
        let Some(by) = shift.plain() else { return sliding };
        let is_name = |index: &usize| matches!(field.thing(*index).what, What::Label(_));
        let is_wire = |index: &usize| matches!(field.thing(*index).what, What::Wire(_));
        for wire in moving.iter().filter(|index| is_wire(index)) {
            // A name that only this wire holds goes where the wire goes.
            let rides = |name: &usize| {
                let mut others =
                    drawn.touching(*name).iter().filter(|other| moving.contains(*other) && !is_name(other));
                along.contains(name) && is_name(name) && others.next() == Some(wire) && others.next().is_none()
            };
            let line = field.thing(*wire).line;
            let (mut fixed, mut riding, mut alone) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
            for other in drawn.touching(*wire) {
                let points = line.contacts(&field.thing(*other).line);
                if !moving.contains(other) {
                    alone.extend(points.filter(|point| held.get(point).is_some_and(|movers| movers.len() == 1)));
                } else if rides(other) {
                    riding.extend(points);
                } else {
                    fixed.extend(points);
                }
            }
            alone.retain(|point| !fixed.contains(point));
            if let Some((line, points)) = slid(&line, by, &fixed, &riding, &alone) {
                sliding.lines.insert(*wire, line);
                sliding.points.extend(points);
            }
        }
        sliding
    }
}

/// None if the wire would turn around, or lose something that touches it.
fn slid(
    line: &Line,
    by: Point,
    fixed: &BTreeSet<Point>,
    riding: &BTreeSet<Point>,
    alone: &BTreeSet<Point>,
) -> Option<(Line, Vec<(Point, Point)>)> {
    let across = match (line.from.x == line.to.x, line.from.y == line.to.y) {
        (true, false) => Point::nm(by.x, 0),
        (false, true) => Point::nm(0, by.y),
        _ => return None,
    };
    let end = |end: Point| if alone.contains(&end) { end + across } else { end + by };
    let new = Line { from: end(line.from), to: end(line.to) };
    let points = alone.union(riding).map(|point| {
        let is_end = *point == line.from || *point == line.to;
        (*point, if is_end { end(*point) } else { *point + across })
    });
    let points: Vec<(Point, Point)> = points.collect();
    let holds_all = points.iter().all(|(_, to)| new.holds(*to)) && fixed.iter().all(|point| new.holds(*point + by));
    (holds_all && direction(&new) == direction(line)).then_some((new, points))
}

fn direction(line: &Line) -> (i64, i64) {
    let along = line.to - line.from;
    (along.x.signum(), along.y.signum())
}
