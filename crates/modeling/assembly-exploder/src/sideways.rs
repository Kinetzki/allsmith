//! Parts that leave sideways, out of the one they are joined to (A467).

use glam::DVec3;

use crate::{
    Assembly,
    direction::is_same,
    relation::Relation,
    scale::Scale,
    seen::{LastViews, Seen, View},
    tree::{Holder, Tree},
};

/// The cosine from which on a joint has the same axis as the direction in which most parts leave: less than 3° between
/// them.
const ALONG: f64 = 0.999;
/// Of the smaller one's lines: up to this share, two parts only stand beside each other.
const BESIDE: f64 = 0.01;
/// From this share on, one can hold the other back.
const COVERED: f64 = 0.3;
/// Parts that stand beside each other belong together from this share of lines on that are close to each other.
const NEAR: f64 = 0.25;
/// A side is free when the part lies on that side of its holder on this share of the common lines, and on the opposite
/// side on none.
const FREE: f64 = 0.8;

/// Where a part leaves the one that holds it.
#[derive(Clone, Copy)]
pub struct Exit {
    /// The number of the axis.
    pub axis: usize,
    pub is_up: bool,
    /// Until it is clear of its holder.
    pub way: f64,
}

/// The parts that leave sideways, and the axes along which they do.
pub struct Exits {
    pub axes: Vec<DVec3>,
    pub of_parts: Vec<Option<Exit>>,
}

/// A part that may leave its holder sideways: along the axis of its joint, or across to most others when it is stuck.
struct Search {
    part: usize,
    holder: usize,
    axis: Option<usize>,
    is_stuck: bool,
}

impl Exits {
    /// Each part takes the first free side, if it leaves sideways.
    pub fn new(assembly: &Assembly<'_>, views: &mut LastViews<'_>) -> Self {
        let Assembly { parts, main, tree, scale, .. } = assembly;
        let mut axes: Vec<DVec3> = Vec::new();
        let mut number = |axis: DVec3| {
            axes.iter().position(|known| is_same(*known, axis)).unwrap_or_else(|| {
                axes.push(axis);
                axes.len() - 1
            })
        };
        let search = |(part, holder): (usize, &Option<Holder>)| {
            let Holder { part: holder, axis } = (*holder)?;
            let axis = axis.filter(|axis| axis.dot(main.direction()).abs() < ALONG);
            let is_stuck = is_stuck(&parts[part].seen, &parts[holder].seen, *scale);
            (axis.is_some() || is_stuck).then(|| Search { part, holder, axis: axis.map(&mut number), is_stuck })
        };
        let searches: Vec<Search> = tree.holders.iter().enumerate().filter_map(search).collect();
        let across = main.across().map(number);

        let mut of_parts: Vec<Option<Exit>> = vec![None; parts.len()];
        let mut look = |axis: usize, may_leave: &dyn Fn(&Search) -> bool| {
            let view = views.along(axes[axis]);
            for search in searches.iter().filter(|search| may_leave(search)) {
                if of_parts[search.part].is_none() {
                    of_parts[search.part] = exit(search, axis, view, *scale);
                }
            }
        };
        for axis in 0..axes.len() {
            look(axis, &|search| search.axis == Some(axis));
        }
        for axis in across {
            look(axis, &|search| search.is_stuck);
        }
        Self { axes, of_parts }
    }

    pub fn axis(&self, part: usize) -> Option<usize> {
        Some(self.of_parts[part]?.axis)
    }

    /// What takes a part along sideways, when it is joined to something that leaves along another axis than its own.
    pub fn carrier(&self, part: usize, tree: &Tree) -> Option<usize> {
        let mut others = tree.inwards(part).skip_while(|holder| self.axis(*holder) == self.axis(part));
        others.find(|holder| self.of_parts[*holder].is_some())
    }

    /// Whether a part leaves on the upper side of its axis. What is joined to a part that leaves along the same axis goes
    /// to the same side. `None` for a part that does not leave sideways.
    pub fn is_up(&self, part: usize, tree: &Tree) -> Option<bool> {
        let axis = self.axis(part)?;
        let same = tree.inwards(part).map_while(|holder| self.of_parts[holder].filter(|exit| exit.axis == axis));
        same.last().map(|exit| exit.is_up)
    }
}

/// Whether a part cannot leave its holder upwards or downwards, or stands beside it.
fn is_stuck(part: &Seen, holder: &Seen, scale: Scale) -> bool {
    let relation = Relation::between(part, holder, scale);
    let shared = part.bounds.shared(&holder.bounds);
    let is_close = shared.z > scale.finest() && shared.truncate().min_element() > -scale.gap();
    match relation {
        Some(relation) if relation.covered > BESIDE => relation.covered > COVERED && relation.is_caught(),
        _ => is_close,
    }
}

fn exit(search: &Search, axis: usize, view: &View<'_>, scale: Scale) -> Option<Exit> {
    let (part, holder) = (view.part(search.part)?, view.part(search.holder)?);
    let Relation { above, below, covered, near, up, down } = Relation::between(part, holder, scale)?;
    let is_up = if covered <= BESIDE && near > NEAR {
        up <= down
    } else if covered >= COVERED && below == 0.0 && above >= FREE {
        true
    } else if covered >= COVERED && above == 0.0 && below >= FREE {
        false
    } else {
        return None;
    };
    let until_clear = if is_up { up } else { down };
    Some(Exit { axis, is_up, way: until_clear.max(0.0) + scale.gap() })
}
