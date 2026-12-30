//! What a repeated layout must not break. That is left out and named (A799).

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    sync::Arc,
};

use allsmith_board_checker::{check, check_new};
use allsmith_copper_geometry::Copper;
use allsmith_electronics_model::{Area, NetName};
use allsmith_electronics_state::{BoardItem, BoardRule, BoardState, FootprintOwner};

use super::{changes::counts, copper::Laid, layout::Layout, pattern::Pattern};
use crate::{Remark, in_the_way::Obstacle, part::name, words::listed};

const TOO_CLOSE: [BoardRule; 7] = [
    BoardRule::Clearance,
    BoardRule::ShortingItems,
    BoardRule::CopperEdgeClearance,
    BoardRule::HoleClearance,
    BoardRule::HoleToHole,
    BoardRule::HolesCoLocated,
    BoardRule::ItemsNotAllowed,
];

/// Which component of which group a footprint is.
struct Seats<'l, 'a> {
    pattern: &'l Pattern<'a>,
    /// The position of the group, and that of the component in it.
    seats: HashMap<FootprintOwner, (usize, usize)>,
    moved: HashSet<FootprintOwner>,
}

impl<'l, 'a> Seats<'l, 'a> {
    fn new(pattern: &'l Pattern<'a>, layouts: &[Layout]) -> Self {
        let seats = layouts.iter().enumerate().flat_map(|(index, layout)| {
            let partners = layout.group.partners.iter().enumerate();
            partners.map(move |(place, part)| (pattern.wiring.parts[*part].owner, (index, place)))
        });
        let moved = layouts.iter().flat_map(|layout| &layout.moved).map(|placed| placed.owner);
        Self { pattern, seats: seats.collect(), moved: moved.collect() }
    }

    fn of(&self, item: BoardItem) -> Option<(usize, usize)> {
        self.seats.get(&item.owner()?).copied()
    }

    fn groups_that_moved(&self, items: &[BoardItem]) -> BTreeSet<usize> {
        let moved = items.iter().filter(|item| item.owner().is_some_and(|owner| self.moved.contains(&owner)));
        moved.filter_map(|item| Some(self.of(*item)?.0)).collect()
    }

    /// With the chosen components in place of their counterparts.
    fn of_chosen(&self, items: &[BoardItem]) -> BTreeSet<BoardItem> {
        let of_chosen = items.iter().map(|item| {
            let Some((_, place)) = self.of(*item) else { return *item };
            let owner = self.pattern.wiring.parts[self.pattern.chosen[place]].owner;
            if let BoardItem::Pad { index, .. } = *item {
                BoardItem::Pad { owner, index }
            } else {
                BoardItem::Footprint(owner)
            }
        });
        of_chosen.collect()
    }
}

/// Components of a group that cannot stand where the layout wants them, by their places in it.
#[derive(Default)]
struct Blocked {
    components: BTreeSet<usize>,
    beside: BTreeSet<BoardItem>,
}

/// The groups that cannot be laid out, by their positions, and why. What the chosen components break among themselves,
/// others may break as well. `after` is the board without the new copper.
pub fn misplaced(
    after: &BoardState,
    copper: &Copper,
    pattern: &Pattern,
    layouts: &[Layout],
) -> BTreeMap<usize, Vec<Remark>> {
    let seats = Seats::new(pattern, layouts);
    let mut problems = check(after, copper);
    problems.retain(|problem| TOO_CLOSE.contains(&problem.rule));
    let known = problems.iter().map(|problem| (problem.rule, problem.items.iter().copied().collect()));
    let known: HashSet<(BoardRule, BTreeSet<BoardItem>)> = known.collect();
    let is_new = |rule, items: &[BoardItem]| !known.contains(&(rule, seats.of_chosen(items)));
    let new = problems.iter().filter(|problem| is_new(problem.rule, &problem.items));
    let mut new: Vec<_> = new.map(|problem| (seats.groups_that_moved(&problem.items), problem)).collect();
    // Of two groups in each other's way one can stay. So it comes first what keeps a single one away.
    new.sort_by_key(|(groups, _)| groups.len());
    let mut blocked: BTreeMap<usize, BTreeMap<Obstacle, Blocked>> = BTreeMap::new();
    for (mut groups, problem) in new {
        let Some(last) = groups.pop_last() else { continue };
        if groups.iter().any(|other| blocked.contains_key(other)) {
            continue;
        }
        let blocked = blocked.entry(last).or_default().entry(problem.rule.into()).or_default();
        for item in &problem.items {
            match seats.of(*item) {
                Some((group, place)) if group == last => blocked.components.insert(place),
                _ => blocked.beside.insert(*item),
            };
        }
    }
    let remarks = |(index, blocked): (usize, BTreeMap<Obstacle, Blocked>)| {
        let group = layouts[index].group;
        let remarks = blocked.into_iter().map(|(obstacle, Blocked { components, beside })| {
            let components = components.into_iter().map(|place| pattern.wiring.parts[group.partners[place]]);
            let (items, names): (Vec<_>, Vec<_>) =
                components.map(|placed| (BoardItem::Footprint(placed.owner), name(placed))).unzip();
            let reason = format!("was left out, because {} would be too close to {}", listed(&names), obstacle.name());
            Remark::on(&[items, beside.into_iter().collect()].concat(), name(pattern.like_main(group)), reason)
        });
        (index, remarks.collect())
    };
    blocked.into_iter().map(remarks).collect()
}

/// Why a track or via must not lie where the layout wants it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Fault {
    TooSmall,
    TooClose(Obstacle),
}

impl From<BoardRule> for Fault {
    fn from(rule: BoardRule) -> Self {
        match rule {
            BoardRule::TrackWidth | BoardRule::ViaDiameter | BoardRule::AnnularWidth | BoardRule::DrillOutOfRange => {
                Self::TooSmall
            }
            _ => Self::TooClose(rule.into()),
        }
    }
}

#[derive(Default)]
struct Refused {
    pieces: Vec<BoardItem>,
    beside: BTreeSet<BoardItem>,
}

/// Takes out what would break a rule, and names it by its net with what is in the way.
pub fn refused(new: &mut Laid, after: &BoardState, copper: &Copper) -> Vec<Remark> {
    let mut found: BTreeMap<(Option<NetName>, Fault), Refused> = BTreeMap::new();
    let mut gone = BTreeSet::new();
    loop {
        let mut now = BTreeMap::new();
        for problem in check_new(after, copper, &new.tracks, &new.vias) {
            // Of two new pieces in each other's way one can stay.
            if let [piece, others @ ..] = &problem.items[..]
                && !others.iter().any(|other| now.contains_key(other))
            {
                now.insert(*piece, (Fault::from(problem.rule), others.to_vec()));
            }
        }
        if now.is_empty() {
            break;
        }
        let tracks = new.tracks.iter().map(|track| (BoardItem::Track(track.id), &track.net));
        for (piece, net) in tracks.chain(new.vias.iter().map(|via| (BoardItem::Via(via.id), &via.net))) {
            if let Some((fault, others)) = now.get(&piece) {
                let refused = found.entry((net.clone(), *fault)).or_default();
                refused.pieces.push(piece);
                refused.beside.extend(others);
            }
        }
        new.tracks.retain(|track| !now.contains_key(&BoardItem::Track(track.id)));
        new.vias.retain(|via| !now.contains_key(&BoardItem::Via(via.id)));
        gone.extend(now.into_keys());
    }
    let remarks = found.into_iter().map(|((net, fault), Refused { pieces, beside })| {
        let beside: Vec<_> = beside.into_iter().filter(|item| !gone.contains(item)).collect();
        let reason = match fault {
            Fault::TooSmall => "would be smaller than the rules of the board allow".to_owned(),
            Fault::TooClose(obstacle) => format!("would be too close to {}", obstacle.name()),
        };
        Remark::on(&beside, format!("{}{}", counts(pieces).1, of(net.as_ref())), reason)
    });
    remarks.collect()
}

/// The same for areas that would overlap another one of their net, where neither gives way.
pub fn refused_areas(new: &mut Vec<Arc<Area>>, after: &BoardState) -> Vec<Remark> {
    if new.is_empty() {
        return Vec::new();
    }
    let mut state = after.clone();
    Arc::make_mut(&mut state.board).areas.extend(new.iter().cloned());
    let copper = Copper::new(&state.board, &state.footprints);
    let mut gone = BTreeSet::new();
    let mut remarks = Vec::new();
    for problem in check(&state, &copper) {
        // The new one comes last, because it does so on the board.
        let (BoardRule::ZonesIntersect, [beside, last]) = (problem.rule, &problem.items[..]) else { continue };
        let Some(area) = new.iter().find(|area| BoardItem::Area(area.id) == *last) else { continue };
        if !gone.contains(beside) && gone.insert(*last) {
            let what = format!("1 area{}", of(area.kind.net()));
            remarks.push(Remark::on(&[*beside], what, "would overlap another one, and neither would give way"));
        }
    }
    new.retain(|area| !gone.contains(&BoardItem::Area(area.id)));
    remarks
}

fn of(net: Option<&NetName>) -> String {
    net.map(|net| format!(" of {net}")).unwrap_or_default()
}
