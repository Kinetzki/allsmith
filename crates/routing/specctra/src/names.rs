use std::collections::BTreeSet;

use allsmith_electronics_model::{Bounds, CopperLayer, NetName, Point};
use allsmith_electronics_state::BoardItem;

use crate::{
    classes::{Classes, ViaKind, track_width},
    grid::precision,
    ground::Ground,
    labels::Label,
    nets::Nets,
};

/// The router often leaves the middle of a pad with a tiny piece of 0.3 µm in both directions. In nanometres.
const SLACK: i64 = 500;

/// What the names in a file for the router stand for. Only this leads back from its result to the board.
#[derive(Debug, Clone)]
pub struct Names {
    pub(crate) origin: Point,
    /// Of the board.
    pub(crate) bounds: Bounds,
    /// By how much places and widths may come back changed, in nanometres.
    pub(crate) slack: i64,
    pub(crate) layers: Vec<CopperLayer>,
    pub(crate) nets: Vec<Routed>,
    pub(crate) vias: Vec<ViaKind>,
    /// Of a track, in nanometres.
    pub(crate) least_width: i64,
}

/// A net that the router connects, with what is there already.
#[derive(Debug, Clone)]
pub(crate) struct Routed {
    pub name: NetName,
    pub width: i64,
    /// Where tracks end: in the middle of pads and vias, and at the ends of other tracks.
    pub places: BTreeSet<Point>,
    pub tracks: BTreeSet<Line>,
    pub vias: BTreeSet<Point>,
}

/// A straight piece on one layer. Its ends are sorted.
pub(crate) type Line = (CopperLayer, Point, Point);

impl Names {
    pub(crate) fn new(ground: &Ground, nets: &Nets, classes: &Classes) -> Self {
        let rules = &ground.state.board.rules;
        let routed = nets.to_route.iter().map(|name| Routed {
            name: name.clone(),
            width: track_width(ground, rules.class_of(Some(name))),
            places: BTreeSet::new(),
            tracks: BTreeSet::new(),
            vias: BTreeSet::new(),
        });
        let mut names = Self {
            origin: ground.origin,
            bounds: ground.bounds,
            slack: SLACK.max(2 * precision(ground.bounds)),
            layers: ground.layers.clone(),
            nets: routed.collect(),
            vias: classes.vias.clone(),
            least_width: rules.minimum.track_width.nm(),
        };
        for (index, shape) in ground.copper.shapes().iter().enumerate() {
            let middle = match shape.item {
                BoardItem::Track(_) => None,
                _ if nets.of(index).is_empty() => None,
                _ => ground.middle(shape),
            };
            for net in nets.of(index) {
                if let Some(routed) = names.nets.get_mut(*net) {
                    routed.places.extend(middle);
                }
            }
        }
        names.add_laid(ground);
        names
    }

    fn add_laid(&mut self, ground: &Ground) {
        let board = &ground.state.board;
        for track in &board.tracks {
            if let Some(routed) = self.of(track.net.as_ref()) {
                routed.places.extend([track.from, track.to]);
                routed.tracks.insert(line(track.layer, track.from, track.to));
            }
        }
        for via in &board.vias {
            if let Some(routed) = self.of(via.net.as_ref()) {
                routed.vias.insert(via.at);
            }
        }
    }

    fn of(&mut self, net: Option<&NetName>) -> Option<&mut Routed> {
        let index = self.nets.binary_search_by(|routed| Some(&routed.name).cmp(&net)).ok()?;
        self.nets.get_mut(index)
    }

    /// The position that a name in a result stands for, if it is one of this kind.
    pub(crate) fn position(name: &str, label: fn(usize) -> Label) -> Option<usize> {
        let index = name.get(1..)?.parse::<usize>().ok()?.checked_sub(1)?;
        (label(index).to_string() == name).then_some(index)
    }
}

pub(crate) fn line(layer: CopperLayer, from: Point, to: Point) -> Line {
    (layer, from.min(to), from.max(to))
}
