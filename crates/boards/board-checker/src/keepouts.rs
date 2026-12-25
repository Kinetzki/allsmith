//! Things in places that a keep-out area forbids to them. Copper areas give way to it on their own.

use std::collections::BTreeSet;

use allsmith_copper_geometry::{CopperShape, Hole};
use allsmith_electronics_model::{AreaKind, Bounds, CopperLayer, Forbidden, Layer, LayerSet, NetName, Patch, Point};
use allsmith_electronics_state::{BoardItem, BoardRule};

use crate::{
    clash::shared_layer,
    courtyard::{Courtyard, SHRINK},
    findings::{Finding, Findings, MOST_COUNTED},
    ground::Ground,
    off_limits::OffLimits,
};

/// Of the board or of a footprint.
pub struct Keepout {
    item: BoardItem,
    layers: LayerSet,
    forbids: Forbidden,
    limits: OffLimits,
}

pub fn check(ground: &Ground, findings: &mut Findings) {
    let mut count = 0;
    for keepout in all(ground, None) {
        if count >= MOST_COUNTED {
            return findings.cut_short(BoardRule::ItemsNotAllowed);
        }
        let mut found = BTreeSet::new();
        for layer in keepout.layers.copper(ground.state.board.copper_layers) {
            for shape in ground.copper.near(layer, keepout.limits.bounds()) {
                if keepout.is_broken_by(shape) && ground.is_on_board(shape.item) && found.insert(shape.item) {
                    findings.add(BoardRule::ItemsNotAllowed, || keepout.finding(ground, shape));
                }
            }
        }
        count += found.len();
        keepout.check_bare_holes(ground, findings);
        if keepout.forbids.components {
            keepout.check_components(ground, findings);
        }
    }
}

/// All, or only those that reach into these bounds.
pub fn all(ground: &Ground, around: Option<Bounds>) -> Vec<Keepout> {
    let is_near = |outline: &[Point]| {
        let bounds = Bounds::of(outline.iter().copied());
        around.is_none_or(|around| bounds.is_some_and(|bounds| bounds.overlaps(&around)))
    };
    let areas = ground.state.board.areas.iter().filter(|area| is_near(&area.outline)).filter_map(|area| {
        let AreaKind::Keepout { forbids } = area.kind else { return None };
        let rings = std::iter::once(&area.outline).chain(&area.cutouts).cloned().collect();
        Some(Keepout {
            item: BoardItem::Area(area.id),
            layers: area.layers,
            forbids,
            limits: OffLimits::within(rings)?,
        })
    });
    let placed = ground.state.footprints.iter().filter(|footprint| footprint.is_placed);
    let of_footprints = placed.flat_map(|footprint| {
        footprint.footprint.keepouts.iter().filter_map(move |keepout| {
            let outline: Vec<_> = keepout.outline.iter().map(|corner| footprint.frame().point(*corner)).collect();
            Some(Keepout {
                item: BoardItem::Footprint(footprint.owner),
                layers: footprint.layers(keepout.layers),
                forbids: keepout.forbids,
                limits: is_near(&outline).then(|| OffLimits::within(vec![outline]))??,
            })
        })
    });
    areas.chain(of_footprints).collect()
}

impl Keepout {
    pub fn is_broken_by(&self, shape: &CopperShape) -> bool {
        let is_forbidden = match shape.item {
            BoardItem::Track(_) => self.forbids.tracks,
            BoardItem::Via(_) => self.forbids.vias,
            BoardItem::Pad { .. } => self.forbids.pads,
            _ => false,
        };
        is_forbidden
            && shared_layer(self.layers, shape.layers).is_some()
            && shape.patches.iter().any(|patch| self.limits.is_too_near(patch, 0))
    }

    pub fn finding(&self, ground: &Ground, shape: &CopperShape) -> Finding {
        let patch = shape.patches.iter().find(|patch| self.limits.is_too_near(patch, 0));
        let layer = shared_layer(self.layers, shape.layers);
        self.found(ground, shape.item, shape.net.as_ref(), patch, layer)
    }

    /// Whether a hole goes through here that has no copper around it on any of the layers. KiCad counts them all the
    /// same.
    pub fn is_broken_by_hole(&self, ground: &Ground, hole: &Hole) -> bool {
        let is_forbidden = match hole.item {
            BoardItem::Via(_) => {
                let bare = ground.copper.bare_layers(hole.item);
                let is_here = |layers| shared_layer(self.layers, layers).is_some();
                self.forbids.vias && is_here(bare) && !is_here(hole.layers.without(bare))
            }
            _ => self.forbids.pads && ground.pad(hole.item).is_some_and(|pad| pad.is_only_a_hole()),
        };
        is_forbidden && self.limits.is_too_near(&hole.patch, 0)
    }

    fn check_bare_holes(&self, ground: &Ground, findings: &mut Findings) {
        for hole in ground.copper.holes_near(self.limits.bounds()) {
            if self.is_broken_by_hole(ground, hole) && ground.is_on_board(hole.item) {
                findings.add(BoardRule::ItemsNotAllowed, || {
                    self.found(ground, hole.item, hole.net.as_ref(), Some(&hole.patch), None)
                });
            }
        }
    }

    /// The courtyard stands for the whole component. One without it is not found, as in KiCad.
    fn check_components(&self, ground: &Ground, findings: &mut Findings) {
        for courtyard in ground.courtyards().iter().flatten() {
            if self.layers.iter().any(|layer| layer.side() == Some(courtyard.side))
                && self.item != BoardItem::Footprint(courtyard.owner)
                && courtyard.bounds.overlaps(&self.limits.bounds())
                && let Some(at) = courtyard.shares_with(self.limits.rings(), SHRINK)
            {
                findings.add(BoardRule::ItemsNotAllowed, || self.found_component(ground, courtyard, at));
            }
        }
    }

    fn found(
        &self,
        ground: &Ground,
        item: BoardItem,
        net: Option<&NetName>,
        patch: Option<&Patch>,
        layer: Option<CopperLayer>,
    ) -> Finding {
        let things = match item {
            BoardItem::Track(_) => "tracks",
            BoardItem::Via(_) => "vias",
            _ => "pads",
        };
        Finding {
            items: vec![item, self.item],
            at: patch.and_then(|patch| self.limits.distance(patch)).map(|(_, at)| at).unwrap_or_default(),
            layer: layer.map(Layer::Copper),
            sizes: None,
            text: format!("{} lies in {}, where no {things} are allowed", ground.name(item, net), self.name(ground)),
        }
    }

    fn found_component(&self, ground: &Ground, courtyard: &Courtyard, at: Point) -> Finding {
        let (component, area) = (ground.component(courtyard.owner), self.name(ground));
        Finding {
            items: vec![BoardItem::Footprint(courtyard.owner), self.item],
            at,
            layer: Some(Layer::Courtyard(courtyard.side)),
            sizes: None,
            text: format!("{component} lies in {area}, where no components are allowed"),
        }
    }

    fn name(&self, ground: &Ground) -> String {
        match self.item {
            BoardItem::Footprint(owner) => format!("the keep-out area of {}", ground.component(owner)),
            item => ground.name(item, None),
        }
    }
}
