//! What of a net hangs together.

use std::collections::{BTreeSet, HashMap, HashSet};

use allsmith_copper_geometry::{Copper, Group, Piece};
use allsmith_electronics_model::NetName;
use allsmith_electronics_state::BoardItem;

/// Tells whether the rest of a net stays joined without some of its pieces.
pub struct Joined<'a> {
    copper: &'a Copper,
    whole: HashMap<&'a NetName, Vec<Group>>,
}

impl<'a> Joined<'a> {
    pub fn new(copper: &'a Copper) -> Self {
        Self { copper, whole: HashMap::new() }
    }

    /// Without anything the net can only fall into more groups, so their number tells.
    pub fn stays(&mut self, net: &'a NetName, gone: &HashSet<BoardItem>) -> bool {
        let copper = self.copper;
        let is_left = |shape: &usize| !gone.contains(&copper.shapes()[*shape].item);
        let left = |groups: &[Group]| {
            groups.iter().filter(|group| !group.pieces.is_empty() || group.shapes.iter().any(is_left)).count()
        };
        let whole = self.whole.entry(net).or_insert_with(|| copper.groups(net));
        left(whole) == left(&copper.groups_apart(net, &|item| gone.contains(&item)))
    }
}

/// Pads, drawings and pieces of areas that tracks and vias of the net join.
pub fn joins(copper: &Copper, net: &NetName) -> BTreeSet<(BTreeSet<BoardItem>, Vec<Piece>)> {
    let is_laid = |item: &BoardItem| matches!(item, BoardItem::Track(_) | BoardItem::Via(_));
    let joined = copper.groups(net).into_iter().map(|group| {
        let items = group.shapes.iter().map(|shape| copper.shapes()[*shape].item).filter(|item| !is_laid(item));
        (items.collect::<BTreeSet<_>>(), group.pieces)
    });
    joined.filter(|(items, pieces)| !items.is_empty() || !pieces.is_empty()).collect()
}
