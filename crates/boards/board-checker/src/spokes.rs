//! Pads that too few spokes join with the copper area around them.

use std::{
    cell::OnceCell,
    collections::{HashMap, HashSet},
};

use allsmith_copper_geometry::{CopperShape, RegionMap, distance};
use allsmith_electronics_model::{Angle, AreaFill, AreaJoin, AreaKind, Bounds, Layer, PadKind, PadShape, Patch, Point};
use allsmith_electronics_state::{BoardItem, BoardRule, FilledArea, PlacedPad};

use crate::{
    findings::{Finding, Findings},
    ground::{Ground, TOLERANCE, touch},
};

const MOST_STEPS: usize = 30;

/// The copper of an area on one layer.
struct Fill<'a, 'g> {
    ground: &'a Ground<'g>,
    filled: &'a FilledArea,
    rules: &'a AreaFill,
    least: usize,
    map: &'a RegionMap,
    /// Of each piece, up to two items that touch it. More nobody asks for.
    connected: Vec<OnceCell<Vec<BoardItem>>>,
}

pub fn check(ground: &Ground, findings: &mut Findings) {
    let least = usize::from(ground.minimum().spokes);
    let areas: HashMap<_, _> = ground.state.board.areas.iter().map(|area| (area.id, area)).collect();
    for (filled, map) in ground.state.areas.iter().zip(ground.fills()) {
        let Some(AreaKind::Copper { fill, .. }) = areas.get(&filled.area).map(|area| &area.kind) else { continue };
        let corners = filled.pieces.iter().flat_map(|piece| &piece.outline).copied();
        let (Some(net), Some(bounds)) = (&filled.net, Bounds::of(corners)) else { continue };
        let connected = vec![OnceCell::new(); filled.pieces.len()];
        let fill = Fill { ground, filled, rules: fill, least, map, connected };
        for shape in ground.copper.near(filled.layer, bounds).filter(|shape| shape.net.as_ref() == Some(net)) {
            let BoardItem::Pad { owner, index } = shape.item else { continue };
            let Some(placed) = ground.footprint(owner).filter(|footprint| footprint.is_placed) else { continue };
            let Some(pad) = placed.pad(index).filter(|pad| fill.has_spokes(pad)) else { continue };
            let count = fill.spokes(shape, &pad);
            if (1..least).contains(&count) {
                findings.add(BoardRule::StarvedThermal, || Finding {
                    items: vec![shape.item, BoardItem::Area(filled.area)],
                    at: pad.at,
                    layer: Some(Layer::Copper(filled.layer)),
                    sizes: None,
                    text: format!(
                        "{} has only {count} of at least {least} spokes to {} on {}",
                        ground.name(shape.item, Some(net)),
                        ground.area(filled.area),
                        filled.layer
                    ),
                });
            }
        }
    }
}

impl Fill<'_, '_> {
    fn has_spokes(&self, placed: &PlacedPad) -> bool {
        match placed.pad.rules.area.unwrap_or(self.rules.pads) {
            AreaJoin::Spokes => true,
            AreaJoin::SpokesForHoles => placed.pad.kind == PadKind::Through,
            AreaJoin::Solid | AreaJoin::None => false,
        }
    }

    fn gap(&self, placed: &PlacedPad) -> i64 {
        placed.pad.rules.spoke_gap.unwrap_or(self.rules.spoke_gap).nm()
    }

    /// How many ways lead from the pad into the copper around it, counted as in KiCad.
    fn spokes(&self, shape: &CopperShape, placed: &PlacedPad) -> usize {
        let gap = self.gap(placed);
        let reached = |quarter: i32| {
            let angle = placed.pad.shape.spoke_angle() + Angle::from_degrees(90 * quarter);
            self.map.touched_by(&across_gap(placed, angle, gap), 0)
        };
        let reached: Vec<_> = (0..4).map(reached).filter(|pieces| !pieces.is_empty()).collect();
        // A piece that only this pad is connected to takes no heat away and leads no current further.
        let leads_on = |pieces: &&Vec<usize>| pieces.iter().any(|piece| self.leads_on(*piece, shape.item));
        let mut count = reached.iter().filter(leads_on).count();
        if count < self.least && !reached.is_empty() {
            count += self.drawn(shape, gap);
        }
        // Pieces that all lead nowhere are a mistake of their own.
        if count == 0 { reached.len() } else { count }
    }

    fn leads_on(&self, piece: usize, from: BoardItem) -> bool {
        let connected = self.connected[piece].get_or_init(|| {
            let corners = self.filled.pieces[piece].outline.iter().copied();
            let near =
                Bounds::of(corners).into_iter().flat_map(|bounds| self.ground.copper.near(self.filled.layer, bounds));
            let touches = |shape: &&CopperShape| {
                let mut patches = shape.patches.iter();
                shape.net == self.filled.net
                    && patches.any(|patch| self.map.touched_by(&patch.core, patch.radius).contains(&piece))
            };
            near.filter(touches).map(|shape| shape.item).take(2).collect()
        });
        connected.iter().any(|item| *item != from)
    }

    /// Those that somebody drew from the pad into the copper around it. As in KiCad, a via in the pad counts too, and so
    /// does a track on another layer that ends above or below the copper. Their nets do not matter.
    fn drawn(&self, pad: &CopperShape, gap: i64) -> usize {
        let layers = pad.layers.iter().filter_map(Layer::copper);
        let near = layers.flat_map(|layer| self.ground.copper.near(layer, pad.bounds));
        let is_drawn = |shape: &&CopperShape| match shape.item {
            BoardItem::Pad { .. } => false,
            BoardItem::Track(_) | BoardItem::Via(_) => true,
            _ => shape.layers.contains(Layer::Copper(self.filled.layer)),
        };
        let leads_out = |shape: &CopperShape| {
            let mut corners = shape.patches.iter().flat_map(|patch| patch.core.iter().copied());
            let Some(from) = corners.next() else { return false };
            let to = corners.last().unwrap_or(from);
            let is_at_pad =
                |end: Point| pad.patches.iter().any(|patch| distance(patch, &Patch::disc(end, gap / 2)) == 0.0);
            let is_in_fill = |end: Point| self.map.at(end).is_some();
            if is_at_pad(from) { is_in_fill(to) } else { is_at_pad(to) && is_in_fill(from) }
        };
        let leading_out = near.filter(is_drawn).filter(|shape| touch(shape, pad) && leads_out(shape));
        leading_out.map(|shape| shape.item).collect::<HashSet<_>>().len()
    }
}

/// A line that cuts through a spoke in the middle of the gap around a pad.
fn across_gap(placed: &PlacedPad, angle: Angle, gap: i64) -> [Point; 2] {
    let shape = &placed.pad.shape;
    let [x, y] = angle.direction();
    let bounds = Bounds::around(&shape.patches());
    let (center, [across, up]) = bounds.map_or((Point::ORIGIN, [0.0, 0.0]), |bounds| {
        (bounds.center(), [bounds.width(), bounds.height()].map(|side| ((side + gap) / 2) as f64))
    });
    let place = |along: f64, aside: f64| {
        let [x, y] = [x * along - y * aside, y * along + x * aside];
        placed.frame.point(center + Point::nm(x.round() as i64, y.round() as i64))
    };
    let is_circle = matches!(shape, PadShape::Circle { .. });
    let mut along = if is_circle { across } else { (across / x.abs()).min(up / y.abs()) };
    // The outline of a custom pad may end long before the box around it does.
    for _ in 0..MOST_STEPS {
        let dot = Patch::disc(place(along, 0.0), 0);
        let to_pad = placed.copper.iter().map(|patch| distance(patch, &dot)).fold(f64::INFINITY, f64::min);
        let left = to_pad - gap as f64 / 2.0;
        if left < TOLERANCE as f64 {
            break;
        }
        along -= left;
    }
    [place(along, -gap as f64 / 2.0), place(along, gap as f64 / 2.0)]
}
