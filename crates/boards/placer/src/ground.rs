use allsmith_electronics_model::{AreaKind, Board, Bounds, Forbidden, Layer, LayerSet, Point, Side};
use allsmith_electronics_state::PlacedFootprint;

use crate::{
    copper::{Obstacle, obstacles},
    cover::{Edge, around, cover, ring},
    rooms::{outlines, rooms},
    strips::{outer_layers, strips, surface},
};

/// Beyond any board. Walls all around keep everything inside.
const FAR: i64 = 1_000_000_000_000;

/// The board without the components that are to be placed.
pub struct Ground {
    /// The corners of the edge.
    pub edge: Vec<Point>,
    pub bounds: Bounds,
    /// Where there is no board.
    pub walls: Vec<Bounds>,
    /// Taken on the front and on the back.
    pub rooms: [Vec<Bounds>; 2],
    pub copper: Vec<Obstacle>,
    /// Between pads and the edge.
    pub edge_gap: i64,
}

impl Ground {
    /// `staying` are the components and loose footprints that keep their places.
    pub fn new(board: &Board, edge: Vec<Point>, cutouts: &[Vec<Point>], staying: &[&PlacedFootprint]) -> Self {
        let bounds = Bounds::of(edge.iter().copied()).unwrap_or(Bounds { min: Point::ORIGIN, max: Point::ORIGIN });
        let mut lines: Vec<Edge> = around(bounds);
        lines.extend(ring(&edge));
        lines.extend(cutouts.iter().flat_map(|cutout| ring(cutout)));
        let mut walls = cover(&lines);
        walls.extend(beyond(bounds));
        let edge_gap = board.rules.minimum.copper_to_edge.nm();
        let copper = obstacles(board);
        let mut ground = Self { edge, bounds, walls, rooms: Default::default(), copper, edge_gap };
        for placed in staying {
            ground.add(placed);
        }
        for area in &board.areas {
            if let AreaKind::Keepout { forbids } = &area.kind {
                let mut lines = ring(&area.outline);
                lines.extend(area.cutouts.iter().flat_map(|cutout| ring(cutout)));
                ground.forbid(&lines, area.layers, *forbids);
            }
        }
        ground
    }

    fn add(&mut self, placed: &PlacedFootprint) {
        let outlines = outlines(&placed.footprint, &strips(placed));
        for (all, new) in self.rooms.iter_mut().zip(rooms(placed, &outlines)) {
            all.extend(new);
        }
    }

    fn forbid(&mut self, lines: &[Edge], layers: LayerSet, forbids: Forbidden) {
        let is_on = outer_layers(|layer| layers.contains(Layer::Copper(layer)));
        if forbids.components {
            for (rooms, is_on) in self.rooms.iter_mut().zip(is_on) {
                rooms.extend(is_on.then(|| cover(lines)).into_iter().flatten());
            }
        }
        if forbids.pads {
            let obstacle = |area| Obstacle { area, net: None, is_on };
            self.copper.extend(cover(lines).into_iter().map(obstacle));
        }
    }

    /// In square millimetres, on the front and on the back.
    pub fn free(&self) -> [f64; 2] {
        let inside = |taken: &Bounds| {
            let min = Point::nm(taken.min.x.max(self.bounds.min.x), taken.min.y.max(self.bounds.min.y));
            let max = Point::nm(taken.max.x.min(self.bounds.max.x), taken.max.y.min(self.bounds.max.y));
            if min.x < max.x && min.y < max.y { surface(Bounds { min, max }) } else { 0.0 }
        };
        let walls: f64 = self.walls.iter().map(inside).sum();
        self.rooms.each_ref().map(|rooms| surface(self.bounds) - walls - rooms.iter().map(inside).sum::<f64>())
    }
}

/// Four rectangles around another one.
fn beyond(Bounds { min, max }: Bounds) -> [Bounds; 4] {
    let far = Bounds { min, max }.grown(FAR);
    [
        Bounds { max: Point::nm(min.x, far.max.y), ..far },
        Bounds { min: Point::nm(max.x, far.min.y), ..far },
        Bounds { max: Point::nm(far.max.x, min.y), ..far },
        Bounds { min: Point::nm(far.min.x, max.y), ..far },
    ]
}

/// Front and back as they are counted in all lists.
pub fn index(side: Side) -> usize {
    match side {
        Side::Front => 0,
        Side::Back => 1,
    }
}
