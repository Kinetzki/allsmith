//! Moves things on a page. Every pin keeps its net: wires follow at right angles, and nothing else gets connected.

mod chain;
mod drawn;
mod laying;
mod shift;
mod sliding;
mod ways;

use std::collections::{BTreeMap, BTreeSet};

use allsmith_electronics_model::{LabelId, Length, Point, WireId};

pub use drawn::Drawn;
pub use shift::Shift;

use self::{
    chain::Chain,
    laying::{Held, Laying},
    sliding::Sliding,
};
use crate::{
    field::Field,
    touch::{Line, Thing, What},
};

/// Things that have left their places and are still to be put down.
pub struct Lifted {
    things: Vec<Lift>,
    held: Vec<Held>,
    drawn: Drawn,
    /// The wires among the things, as they lay.
    wires: BTreeMap<WireId, Line>,
    bond: Option<(What, What)>,
}

struct Lift {
    /// As it will be.
    thing: Thing,
    net: usize,
    /// Whether something touches the wire of a name, so that this wire has to keep its length.
    is_fixed: bool,
}

/// What has become of the things, apart from those that everybody can work out: symbols go just where they should.
#[derive(Default)]
pub struct Moved {
    /// New, changed or gone.
    pub wires: Vec<(WireId, Option<Line>)>,
    pub labels: BTreeMap<LabelId, Point>,
    /// Pins whose names have wires of another length now.
    pub names: Vec<(What, Length)>,
}

/// Why something cannot be put down.
#[derive(Debug, Clone, Copy)]
pub enum Blocked {
    /// It would connect another net.
    Touch { what: What, other: What, at: Point },
    /// The name at the pin would do so, however long its wire is.
    Name(What),
    /// There is no way for the wires that hold it.
    Wire(What),
}

/// Takes things off a page, by their places in its field, together with those that nobody needs there without them.
pub fn lift(field: &mut Field, picked: &BTreeSet<usize>, shift: &Shift) -> Lifted {
    let drawn = Drawn::around(field, picked);
    let along = drawn.going_along(field, picked);
    let moving = picked | &along;

    let mut bond = None;
    let mut held: BTreeMap<Point, BTreeSet<usize>> = BTreeMap::new();
    for index in &moving {
        let thing = field.thing(*index);
        for other in drawn.touching(*index).iter().filter(|other| !moving.contains(*other)) {
            let other = field.thing(*other);
            bond = bond.or(Some((thing.what, other.what)));
            if let Some(point) = thing.line.held_at(&other.line) {
                held.entry(point).or_default().insert(*index);
            }
        }
    }

    let sliding = Sliding::new(field, &drawn, &moving, &along, &held, shift);
    let goal = |point: Point| sliding.points.get(&point).copied().unwrap_or_else(|| shift.point(point));
    let things = moving.iter().filter_map(|index| {
        let thing = field.thing(*index);
        let line = match thing.what {
            What::Wire(_) => sliding.lines.get(index).copied().unwrap_or_else(|| shift.line(&thing.line)),
            What::Label(_) => Line::at(goal(thing.line.from)),
            _ => shift.line(&thing.line),
        };
        let end = thing.line.from;
        let inward = thing.inward.map(|inward| shift.point(end + inward) - shift.point(end));
        let mut others = drawn.touching(*index).iter().map(|other| field.thing(*other).line);
        let is_fixed = others.any(|other| thing.line.held_at(&other).is_some_and(|point| point != end));
        let thing = Thing { line, inward, ..thing.clone() };
        Some(Lift { thing, net: drawn.net(*index)?, is_fixed })
    });
    let things = things.collect();
    let wires = moving.iter().filter_map(|index| {
        let Thing { what: What::Wire(id), line, .. } = field.thing(*index) else { return None };
        Some((*id, *line))
    });
    let wires = wires.collect();
    let held = held.iter().filter(|(point, _)| goal(**point) != **point).filter_map(|(point, movers)| {
        // Pins come last. They are what people know by name.
        let mover = *movers.iter().max_by_key(|index| field.thing(**index).what)?;
        let chain = Chain::back_from(field, &moving, *point);
        Some(Held { what: field.thing(mover).what, to: goal(*point), net: drawn.net(mover)?, chain })
    });
    let mut held: Vec<Held> = held.collect();
    if let Some(by) = shift.plain() {
        // From the back to the front, so that parallel wires get their corners side by side and do not cross.
        let ahead = |point: Point| i128::from(point.x) * i128::from(by.x) + i128::from(point.y) * i128::from(by.y);
        held.sort_by_key(|held| ahead(held.to));
    }
    moving.iter().for_each(|index| field.take(*index));
    Lifted { things, held, drawn, wires, bond }
}

impl Lifted {
    /// One of the things and something that stays, if anything drawn connects them.
    pub fn bond(&self) -> Option<(What, What)> {
        self.bond
    }

    /// To be put down on another page, where nothing leads back to what has stayed.
    pub fn onto_other_page(self) -> Self {
        Self { held: Vec::new(), wires: BTreeMap::new(), drawn: self.drawn.on_other_page(), ..self }
    }

    pub fn put_down(self, field: &mut Field) -> Result<Moved, Blocked> {
        let Self { mut things, held, drawn, wires, bond: _ } = self;
        let mut moved = Moved::default();
        let mut laying = Laying::new(field, drawn, held, wires);
        // Names at pins come last, because they can still make room for the others.
        things.sort_by_key(|lift| {
            matches!(lift.thing.what, What::Pin { .. }) && lift.thing.line.from != lift.thing.line.to
        });
        for lift in things {
            let what = lift.thing.what;
            if let What::Label(id) = what {
                moved.labels.insert(id, lift.thing.line.from);
            }
            moved.names.extend(laying.put(lift)?.map(|length| (what, length)));
        }
        laying.lead_all()?;
        moved.wires = laying.finish();
        Ok(moved)
    }
}
