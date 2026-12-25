//! Holes that are too near to each other, whatever their nets are.

use allsmith_copper_geometry::{Hole, distance};
use allsmith_electronics_state::{BoardItem, BoardRule};

use crate::{
    clash::shared_layer,
    findings::{Finding, Findings, MOST_COUNTED, sizes},
    ground::{Ground, TOLERANCE, order},
    names::{about, mm},
    nearest::Nearest,
};

pub struct HolePair<'a> {
    pub rule: BoardRule,
    holes: [&'a Hole; 2],
    gap: f64,
    needed: i64,
}

pub fn check(ground: &Ground, findings: &mut Findings) {
    let mut count = 0;
    for hole in ground.holes() {
        for pair in around(ground, hole).filter(|pair| order(hole.item) < order(pair.items()[1])) {
            findings.add(pair.rule, || pair.finding(ground));
            count += 1;
            if count == MOST_COUNTED {
                findings.cut_short(BoardRule::HoleToHole);
                findings.cut_short(BoardRule::HolesCoLocated);
                return;
            }
        }
    }
}

/// All holes that are too near to this one.
pub fn around<'s>(ground: &'s Ground, hole: &'s Hole) -> impl Iterator<Item = HolePair<'s>> {
    let reach = ground.minimum().hole_to_hole.nm();
    let bounds = hole.patch.bounds().map(|bounds| bounds.grown(reach));
    let others = bounds.into_iter().flat_map(|bounds| ground.copper.holes_near(bounds));
    others.filter_map(move |other| HolePair::of(ground, hole, other))
}

impl<'a> HolePair<'a> {
    /// Only drilled holes count, because slots are milled. Vias of different layers never meet.
    pub fn of(ground: &Ground, hole: &'a Hole, other: &'a Hole) -> Option<Self> {
        let are_vias = matches!((hole.item, other.item), (BoardItem::Via(_), BoardItem::Via(_)));
        if hole.item == other.item
            || hole.is_slot()
            || other.is_slot()
            || are_vias && shared_layer(hole.layers, other.layers).is_none()
        {
            return None;
        }
        let needed = ground.minimum().hole_to_hole.nm();
        let gap = distance(&hole.patch, &other.patch);
        let between_middles = hole.patch.core.first()?.distance(*other.patch.core.first()?);
        let rule = if between_middles <= TOLERANCE as f64 {
            BoardRule::HolesCoLocated
        } else if needed as f64 - gap > TOLERANCE as f64 {
            BoardRule::HoleToHole
        } else {
            return None;
        };
        ground.is_on_board(other.item).then_some(Self { rule, holes: [hole, other], gap, needed })
    }

    pub fn items(&self) -> [BoardItem; 2] {
        self.holes.map(|hole| hole.item)
    }

    pub fn finding(&self, ground: &Ground) -> Finding {
        let [hole, other] = self.holes;
        let sizes = sizes(self.gap, self.needed);
        let text = if self.rule == BoardRule::HolesCoLocated {
            let [hole, other] = self.holes.map(|hole| ground.name(hole.item, hole.net.as_ref()));
            format!("{hole} and {other} have their holes in the same place")
        } else {
            let [hole, other] = self.holes.map(|hole| ground.name_of_hole(hole.item, hole.net.as_ref()));
            let (measured, needed) = (about(sizes.measured), mm(sizes.needed));
            if self.gap > 0.0 {
                format!("{hole} is {measured} away from {other}, but {needed} are needed")
            } else {
                format!("{hole} runs into {other}")
            }
        };
        Finding {
            items: self.items().to_vec(),
            at: Nearest::between(&hole.patch, &other.patch).map(Nearest::middle).unwrap_or_default(),
            layer: None,
            sizes: Some(sizes),
            text,
        }
    }
}
