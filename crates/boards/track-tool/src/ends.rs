//! Finds where a track begins and ends (A170).

use std::{iter, slice};

use allsmith_copper_geometry::{Copper, CopperShape, distance};
use allsmith_electronics_model::{Bounds, CopperLayer, Layer, LayerSet, Length, NetName, Patch, Point};
use allsmith_electronics_state::{BoardItem, BoardState};

use crate::End;

/// They come after pads and before tracks.
const OF_VIAS: u8 = 1;
/// Places on oblique tracks are rounded, so an end can miss them by this much.
const ROUNDING: f64 = 2.0;

pub struct Ends<'a> {
    pub state: &'a BoardState,
    pub copper: &'a Copper,
    pub grid: Length,
    pub reach: Length,
}

/// Where a track begins or ends, and what is there already.
pub struct Place {
    pub at: Point,
    pub item: Option<BoardItem>,
    pub net: Option<NetName>,
    /// Those that the item joins, or would join if a track ended at it there.
    pub layers: LayerSet,
}

impl Place {
    pub fn end(&self) -> End {
        End { at: self.at, item: self.item }
    }
}

impl Ends<'_> {
    /// The place under the pointer, and the layer that a track from there lies on.
    pub fn begin(&self, pointer: Point, wanted: CopperLayer, shown: LayerSet) -> (CopperLayer, Place) {
        let others = shown.copper(self.state.board.copper_layers).filter(|layer| *layer != wanted);
        let found = iter::once(wanted).chain(others).find_map(|layer| {
            let place = self.thing_at(pointer, self.reach.nm(), layer, |_| true)?;
            Some((layer, place))
        });
        found.unwrap_or_else(|| (wanted, self.on_grid(pointer, wanted)))
    }

    /// The same as `begin` gave it, wherever the pointer is by now.
    pub fn start(&self, at: Point, layer: CopperLayer) -> Place {
        let thing = self.thing_at(at, 0, layer, |_| true);
        thing.map_or_else(|| self.bare(at, layer), |thing| Place { at, ..thing })
    }

    /// Foreign things under the pointer are nothing to end at. A track without a net may end anywhere and gets the net
    /// of what is there.
    pub fn end(&self, pointer: Point, layer: CopperLayer, net: Option<&NetName>) -> Place {
        let is_wanted = |found: Option<&NetName>| net.is_none() || found == net;
        let thing = self.thing_at(pointer, self.reach.nm(), layer, is_wanted);
        thing.unwrap_or_else(|| self.on_grid(pointer, layer))
    }

    fn on_grid(&self, point: Point, layer: CopperLayer) -> Place {
        let step = self.grid.nm().max(1);
        let [x, y] = [point.x, point.y].map(|along| (along + step / 2).div_euclid(step) * step);
        self.bare(Point::nm(x, y), layer)
    }

    /// A place with nothing to end at. Within a copper area or drawing, a track belongs to its net.
    fn bare(&self, at: Point, layer: CopperLayer) -> Place {
        let dot = Patch::disc(at, 0);
        let near = Bounds::of([at]).into_iter().flat_map(|bounds| self.copper.near(layer, bounds));
        let is_drawing = |shape: &&CopperShape| matches!(shape.item, BoardItem::Drawing(_));
        let mut drawings = near.filter(is_drawing).filter(|shape| touches(&shape.patches, &dot));
        let area = || self.copper.area_at(layer, at).and_then(|area| area.net.clone());
        let net = drawings.find_map(|shape| shape.net.clone()).or_else(area);
        Place { at, item: None, net, layers: LayerSet::default() }
    }

    /// What lies exactly here comes first, then pads, then vias, then tracks.
    fn thing_at(
        &self,
        point: Point,
        reach: i64,
        layer: CopperLayer,
        is_wanted: impl Fn(Option<&NetName>) -> bool,
    ) -> Option<Place> {
        let dot = Patch::disc(point, reach.max(0));
        let bounds = dot.bounds()?;
        let shapes = self.copper.near(layer, bounds).filter(|shape| touches(&shape.patches, &dot));
        let on_shapes = shapes.filter_map(|shape| {
            let (rank, at) = self.place_on(shape, &dot)?;
            Some((rank, at, shape.item, &shape.net, shape.layers.and(self.copper.bare_layers(shape.item))))
        });
        // A via without a ring here gets one from a track that ends in its hole.
        let is_bare = |item| self.copper.bare_layers(item).contains(Layer::Copper(layer));
        let holes = self.copper.holes_near(bounds).filter(|hole| is_bare(hole.item));
        let holes = holes.filter(|hole| touches(slice::from_ref(&hole.patch), &dot));
        let in_holes =
            holes.filter_map(|hole| Some((OF_VIAS, *hole.patch.core.first()?, hole.item, &hole.net, hole.layers)));
        let places = on_shapes.chain(in_holes).filter(|(_, _, _, net, _)| is_wanted(net.as_ref()));
        let (_, at, item, net, layers) = places.min_by_key(|(rank, at, ..)| {
            let away = at.distance(point);
            (away > ROUNDING, *rank, away as i64)
        })?;
        Some(Place { at, item: Some(item), net: net.clone(), layers })
    }

    fn place_on(&self, shape: &CopperShape, dot: &Patch) -> Option<(u8, Point)> {
        match shape.item {
            BoardItem::Pad { owner, index } => {
                let footprint = self.state.footprint(owner).filter(|footprint| footprint.is_placed)?;
                Some((0, footprint.pad(index)?.at))
            }
            BoardItem::Via(_) => Some((OF_VIAS, shape.bounds.center())),
            BoardItem::Track(_) => Some((2, on_track(shape.patches.first()?, dot)?)),
            _ => None,
        }
    }
}

fn touches(patches: &[Patch], dot: &Patch) -> bool {
    patches.iter().any(|patch| distance(patch, dot) == 0.0)
}

/// An end of the track when it is near, otherwise the nearest place on its middle line.
fn on_track(track: &Patch, dot: &Patch) -> Option<Point> {
    let ([point], [from, to]) = (&dot.core[..], &track.core[..]) else { return None };
    let nearer = if from.distance(*point) <= to.distance(*point) { from } else { to };
    if from == to || nearer.distance(*point) <= dot.radius.max(track.radius) as f64 {
        return Some(*nearer);
    }
    let (way, beside) = (*to - *from, *point - *from);
    let [x, y] = [way.x as f64, way.y as f64];
    let part = ((beside.x as f64 * x + beside.y as f64 * y) / (x * x + y * y)).clamp(0.0, 1.0);
    Some(*from + Point::nm((x * part).round() as i64, (y * part).round() as i64))
}
