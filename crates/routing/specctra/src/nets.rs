//! Which nets the router connects, and which copper belongs to them.

use std::collections::BTreeSet;

use allsmith_copper_geometry::Copper;
use allsmith_electronics_model::NetName;
use allsmith_electronics_state::BoardItem;

use crate::ground::Ground;

pub struct Nets {
    /// In the order of their names. They are the first nets in the file.
    pub to_route: Vec<NetName>,
    /// How many nets the file has.
    pub count: usize,
    pub open: usize,
    /// The nets in the file for each shape of the copper.
    of_shapes: Vec<Vec<usize>>,
}

impl Nets {
    pub fn new(ground: &Ground, chosen: Option<&BTreeSet<NetName>>) -> Self {
        let copper = ground.copper;
        let with_area: BTreeSet<&NetName> =
            ground.state.board.areas.iter().filter_map(|area| area.kind.net()).collect();
        let of_shapes = vec![Vec::new(); copper.shapes().len()];
        let mut nets = Self { to_route: Vec::new(), count: 0, open: 0, of_shapes };
        let mut others = Vec::new();
        for net in copper.nets() {
            let groups = placed_groups(ground, copper, net);
            let Some(open) = groups.len().checked_sub(1) else { continue };
            if chosen.map_or(open > 0 || with_area.contains(net), |chosen| chosen.contains(net)) {
                nets.to_route.push(net.clone());
                nets.open += open;
                nets.add(groups.iter().flatten());
            } else {
                others.push(net);
            }
        }
        // What belongs together but is not to be connected becomes a net for each part, so that the router finds
        // nothing open there.
        let laid = copper.with_areas(&[]);
        for net in others {
            for group in placed_groups(ground, &laid, net) {
                nets.add(&group);
            }
        }
        nets.join_ties(copper);
        nets
    }

    /// Several where a footprint joins nets on purpose. None for copper without a net.
    pub fn of(&self, shape: usize) -> &[usize] {
        self.of_shapes.get(shape).map_or(&[], Vec::as_slice)
    }

    fn add<'a>(&mut self, shapes: impl IntoIterator<Item = &'a usize>) {
        for shape in shapes {
            self.of_shapes[*shape].push(self.count);
        }
        self.count += 1;
    }

    /// What a footprint draws between pads belongs to their nets (A176). Other nets have to keep away from it.
    fn join_ties(&mut self, copper: &Copper) {
        for (shape, nets) in copper.shapes().iter().zip(&mut self.of_shapes) {
            if let BoardItem::Footprint(_) = shape.item {
                nets.extend(shape.tied.iter().filter_map(|net| self.to_route.binary_search(net).ok()));
            }
        }
    }
}

/// The shapes of each part of a net that is joined already. What belongs to components without a place does not count.
fn placed_groups(ground: &Ground, copper: &Copper, net: &NetName) -> Vec<Vec<usize>> {
    let is_placed = |shape: &usize| ground.is_placed(copper.shapes()[*shape].item);
    let groups = copper.groups(net).into_iter().map(|group| group.shapes.into_iter().filter(is_placed).collect());
    groups.filter(|shapes: &Vec<usize>| !shapes.is_empty()).collect()
}
