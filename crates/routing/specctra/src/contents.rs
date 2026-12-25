//! Tells the router about everything on the board that is in its way.

use std::{borrow::Cow, slice};

use allsmith_copper_geometry::{Clearance, CopperShape};
use allsmith_electronics_model::{AreaKind, Bounds, Layer, LayerSet, Patch, Point};
use allsmith_electronics_state::BoardItem;

use crate::{
    components::{Components, Pin},
    distances::{Distances, Need},
    grid::{At, Um, spot, steps_up},
    ground::Ground,
    keepouts::{Keepouts, Kept},
    labels::Label,
    lists::Lists,
    nets::Nets,
    padstacks::Padstacks,
    regions::region,
    surfaces::{Surface, pieces, surfaces},
};

pub struct Contents<'a> {
    ground: &'a Ground<'a>,
    pub distances: Distances,
    pub padstacks: Padstacks,
    pub components: Components,
    pub keepouts: Keepouts,
    pub wiring: Lists,
}

impl<'a> Contents<'a> {
    pub fn new(ground: &'a Ground<'a>, nets: &Nets) -> Self {
        let mut contents = Self {
            ground,
            distances: Distances::new(ground),
            padstacks: Padstacks::default(),
            components: Components::default(),
            keepouts: Keepouts::default(),
            wiring: Lists::default(),
        };
        contents.add_copper(nets);
        contents.add_bare_holes();
        contents.add_regions();
        contents
    }

    /// Each shape gets into the file, one way or the other: the router runs into what it does not know.
    fn add_copper(&mut self, nets: &Nets) {
        let ground = self.ground;
        for (index, shape) in ground.copper.shapes().iter().enumerate() {
            if !ground.has(shape.item, shape.bounds) {
                continue;
            }
            // A via gets the rings that it lacks as soon as the router joins a track to it.
            let bare = ground.copper.bare_layers(shape.item);
            let shape = &*match bare.is_empty() {
                true => Cow::Borrowed(shape),
                false => Cow::Owned(CopperShape { layers: shape.layers.and(bare), ..shape.clone() }),
            };
            let nets = nets.of(index);
            let distance = self.distances.class(Need::Copper(shape.clearance));
            if nets.is_empty() && !matches!(shape.item, BoardItem::Pad { .. }) {
                self.keepouts.add(Kept::Out, &ground.names(shape.layers), self.seen(&shape.patches), distance);
            } else if !self.add_track(shape, nets, distance) && !self.add_via(shape, nets, distance) {
                self.add_pin(shape, nets, distance);
            }
        }
    }

    /// False for what is no track, and for one that the router would pass over: without length, or not wholly on the
    /// board.
    fn add_track(&mut self, shape: &CopperShape, nets: &[usize], distance: Label) -> bool {
        let (BoardItem::Track(_), &[net], [Patch { core, radius }]) = (shape.item, nets, &*shape.patches) else {
            return false;
        };
        let &[from, to] = core.as_slice() else { return false };
        let ground = self.ground;
        let [start, end] = [from, to].map(|place| spot(place, ground.origin));
        if start == end || ![from, to].iter().all(|place| ground.bounds.contains(*place)) {
            return false;
        }
        for layer in (0..ground.layers.len()).filter(|index| ground.is_on(shape.layers, *index)) {
            let layer = Label::Layer(layer);
            let path = format!("path {layer} {} {} {}", Um(steps_up(2 * radius)), At(start), At(end));
            self.add_wiring(format!("wire ({path})"), net, distance);
        }
        true
    }

    fn add_via(&mut self, shape: &CopperShape, nets: &[usize], distance: Label) -> bool {
        let (BoardItem::Via(_), &[net], [Patch { core, .. }]) = (shape.item, nets, &*shape.patches) else {
            return false;
        };
        let &[at] = core.as_slice() else { return false };
        let padstack = self.padstacks.name(self.ground, shape, at);
        self.add_wiring(format!("via {padstack} {}", At(spot(at, self.ground.origin))), net, distance);
        true
    }

    /// The router may join what is fixed, but neither move nor remove it.
    fn add_wiring(&mut self, piece: String, net: usize, distance: Label) {
        let net = Label::Net(net);
        self.wiring.add(format_args!("{piece} (net {net}) (clearance_class {distance}) (type fix)"));
    }

    fn add_pin(&mut self, shape: &CopperShape, nets: &[usize], distance: Label) {
        let Some(at) = self.ground.middle(shape) else { return };
        let padstack = self.padstacks.name(self.ground, shape, at);
        let pin = Pin { padstack, at: spot(at, self.ground.origin), distance, nets: nets.to_vec() };
        self.components.add(shape.item.owner(), pin);
    }

    /// The router only knows holes with copper around them.
    fn add_bare_holes(&mut self) {
        let ground = self.ground;
        for hole in ground.copper.holes().iter().filter(|hole| !hole.is_plated) {
            if hole.patch.bounds().is_some_and(|bounds| ground.has(hole.item, bounds)) {
                let to_copper = ground.copper.needed_to_hole(Clearance::default(), hole);
                let distance = self.distances.class(Need::Hole { to_copper, is_round: !hole.is_slot() });
                let surfaces = self.seen(slice::from_ref(&hole.patch));
                self.keepouts.add(Kept::Out, &ground.names(hole.layers), surfaces, distance);
            }
        }
    }

    fn add_regions(&mut self) {
        let ground = self.ground;
        for cutout in ground.cutouts {
            self.add_region(Kept::Out, LayerSet::ALL_COPPER, cutout, &[], Need::Edge);
        }
        let need = Need::Copper(ground.copper.clearance_of(None));
        for area in ground.state.areas.iter().filter(|area| area.net.is_none()) {
            let layers = LayerSet::from_iter([Layer::Copper(area.layer)]);
            for piece in &area.pieces {
                self.add_region(Kept::Out, layers, &piece.outline, &piece.holes, need);
            }
        }
        for area in &ground.state.board.areas {
            if let AreaKind::Keepout { forbids } = &area.kind
                && let Some(kept) = Kept::by(forbids)
            {
                self.add_region(kept, area.layers, &area.outline, &area.cutouts, Need::Nothing);
            }
        }
        for footprint in ground.footprints.values() {
            for keepout in &footprint.footprint.keepouts {
                if let Some(kept) = Kept::by(&keepout.forbids) {
                    let outline: Vec<_> =
                        keepout.outline.iter().map(|corner| footprint.frame().point(*corner)).collect();
                    self.add_region(kept, footprint.layers(keepout.layers), &outline, &[], Need::Nothing);
                }
            }
        }
    }

    fn add_region(&mut self, kept: Kept, layers: LayerSet, outline: &[Point], cutouts: &[Vec<Point>], need: Need) {
        let ground = self.ground;
        if Bounds::of(outline.iter().copied()).is_some_and(|bounds| bounds.overlaps(&ground.bounds)) {
            let inside = pieces(&region(outline, cutouts, ground.origin)).into_iter().map(Surface::Polygon);
            let distance = self.distances.class(need);
            self.keepouts.add(kept, &ground.names(layers), inside.collect(), distance);
        }
    }

    fn seen(&self, patches: &[Patch]) -> Vec<Surface> {
        patches.iter().flat_map(|patch| surfaces(patch, self.ground.origin)).collect()
    }
}
