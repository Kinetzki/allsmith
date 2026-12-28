//! Which one of two parts goes up, and how far.

use crate::{relation::Relation, scale::Scale, seen::Seen, walls::walls_around};

/// One part goes at least `way` further up than another one.
#[derive(Clone, Copy)]
pub struct Order {
    pub low: usize,
    pub high: usize,
    pub way: f64,
    /// The way when the two change places.
    pub way_round: f64,
    /// How sure it is that the one lies above the other.
    pub clarity: f64,
}

impl Order {
    /// `None` when the two have nothing to do with each other. Each comes with its number.
    pub fn between(a: (usize, &Seen), b: (usize, &Seen), are_joined: bool, scale: Scale) -> Option<Self> {
        let relation = Relation::between(b.1, a.1, scale);
        let (is_up, up, down, clarity) = if let Some(relation) = relation.filter(Relation::is_clear) {
            let Relation { above, below, covered, up, down, .. } = relation;
            (above > below, up, down, 1.0 + (above - below).abs() * covered)
        } else {
            let (one, other) = (&a.1.bounds, &b.1.bounds);
            let share_room = one.shared(other).min_element() > scale.finest();
            let is_close = || relation.is_some_and(|relation| relation.is_close());
            let is_between = |part, outer| walls_around(part, outer, scale).is_some();
            let is_between_walls = || is_between(one, b.1) || is_between(other, a.1);
            if !share_room || !(are_joined || is_close() || is_between_walls()) {
                return None;
            }
            let middle = other.middle().z - one.middle().z;
            let clarity = (middle.abs() / scale.0).min(1.0);
            (middle >= 0.0, one.high.z - other.low.z, other.high.z - one.low.z, clarity)
        };
        let [up, down] = [up, down].map(|until_clear| (until_clear + scale.gap()).max(0.0));
        let order = Self { low: a.0, high: b.0, way: up, way_round: down, clarity };
        Some(if is_up { order } else { order.turned_round() })
    }

    /// What is known already, so that all others give way to it: a part goes above another one, or below it.
    pub fn known(other: usize, part: usize, is_above: bool, way: f64) -> Self {
        let (low, high) = if is_above { (other, part) } else { (part, other) };
        Self { low, high, way: way.max(0.0), way_round: way.max(0.0), clarity: f64::INFINITY }
    }

    pub fn turned_round(self) -> Self {
        Self { low: self.high, high: self.low, way: self.way_round, way_round: self.way, ..self }
    }
}
