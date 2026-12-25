//! Finds where a track begins and ends (A170).

use std::iter;

use allsmith_copper_geometry::{Copper, CopperShape, distance};
use allsmith_electronics_model::{Bounds, CopperLayer, LayerSet, Length, NetName, Patch, Point};
use allsmith_electronics_state::{BoardItem, BoardState};

use crate::End;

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
    /// Those that the item joins.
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
        let is_wanted = |shape: &CopperShape| net.is_none() || shape.net.as_ref() == net;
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
        let mut drawings = near.filter(|shape| matches!(shape.item, BoardItem::Drawing(_)) && touches(shape, &dot));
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
        is_wanted: impl Fn(&CopperShape) -> bool,
    ) -> Option<Place> {
        let dot = Patch::disc(point, reach.max(0));
        let near = self.copper.near(layer, dot.bounds()?).filter(|shape| is_wanted(shape) && touches(shape, &dot));
        let places = near.filter_map(|shape| {
            let (rank, at) = self.place_on(shape, &dot)?;
            let away = at.distance(point);
            Some(((away > ROUNDING, rank, away as i64), shape, at))
        });
        let (_, shape, at) = places.min_by_key(|(order, ..)| *order)?;
        Some(Place { at, item: Some(shape.item), net: shape.net.clone(), layers: shape.layers })
    }

    fn place_on(&self, shape: &CopperShape, dot: &Patch) -> Option<(u8, Point)> {
        match shape.item {
            BoardItem::Pad { owner, index } => {
                let footprint = self.state.footprint(owner).filter(|footprint| footprint.is_placed)?;
                Some((0, footprint.pad(index)?.at))
            }
            BoardItem::Via(_) => Some((1, shape.bounds.center())),
            BoardItem::Track(_) => Some((2, on_track(shape.patches.first()?, dot)?)),
            _ => None,
        }
    }
}

fn touches(shape: &CopperShape, dot: &Patch) -> bool {
    shape.patches.iter().any(|patch| distance(patch, dot) == 0.0)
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
