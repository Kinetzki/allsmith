//! Gathers what the copper of an area on one layer depends on.

use std::{
    borrow::Cow,
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};

use allsmith_copper_geometry::{Clearance, CopperShape, RegionMap};
use allsmith_electronics_model::{
    Area, AreaFill, AreaJoin, AreaKind, Bounds, CopperLayer, Layer, LayerSet, MAX_DEVIATION, NetName, PadKind, Patch,
    Point, Region,
};
use allsmith_electronics_state::{BoardItem, FilledArea, Outline, PlacedPad};

use crate::{
    Ground,
    spokes::{Spoke, spokes},
};

/// Added to every distance, as in KiCad, so that rounding never makes one too small.
pub const MARGIN: i64 = 500;
/// The least that KiCad accepts for the smallest width of an area.
const LEAST_WIDTH: i64 = 25_000;
/// Taken off half of the smallest width, so that copper which is exactly that wide stays.
const TOLERANCE: i64 = 1_000;

/// A copper area, whatever the layer.
pub struct CopperArea<'a> {
    pub area: &'a Area,
    pub net: Option<&'a NetName>,
    pub priority: u32,
    pub fill: &'a AreaFill,
    clearance: Clearance,
    bounds: Bounds,
    outline: RegionMap,
    min_width: i64,
    /// The area gets narrower by this much on every side and then wider again. What is too thin gets lost.
    half: i64,
}

/// Everything the copper depends on. From two equal ones comes the same copper.
#[derive(Hash)]
pub struct Job<'a> {
    pub outline: &'a [Point],
    /// The edge of the board, if it has one.
    pub board: Option<&'a [Point]>,
    pub min_width: i64,
    pub half: i64,
    pub obstacles: Vec<Obstacle<'a>>,
    pub surfaces: Vec<Surface<'a>>,
    /// Copper of the same net that comes first. What it leaves is filled however narrow it is, because both touch.
    pub first: Vec<&'a Region>,
    /// Around the area's own pads. Only spokes lead across.
    pub gaps: Vec<Obstacle<'a>>,
    pub spokes: Vec<Spoke>,
    /// The holes of the pads with spokes. As in KiCad, the spokes end there.
    pub drills: Vec<Obstacle<'a>>,
}

/// A point, a line or a polygon, and how far the narrowed area stays away from it.
#[derive(Hash)]
pub struct Obstacle<'a> {
    pub core: Cow<'a, [Point]>,
    pub radius: i64,
}

/// The same for a surface with holes that can be filled.
#[derive(Hash)]
pub struct Surface<'a> {
    pub outline: Cow<'a, [Point]>,
    pub holes: &'a [Vec<Point>],
    pub radius: i64,
}

/// A place where no area may have copper.
pub struct Keepout<'a> {
    layers: LayerSet,
    outline: Cow<'a, [Point]>,
    holes: &'a [Vec<Point>],
}

/// In the order of the board.
pub fn copper_areas<'a>(ground: &Ground<'a>) -> Vec<CopperArea<'a>> {
    let areas = ground.board.areas.iter().filter_map(|area| {
        let AreaKind::Copper { net, priority, fill } = &area.kind else { return None };
        let of_class = ground.copper.clearance_of(net.as_ref()).usual;
        let min_width = fill.min_width.nm().max(LEAST_WIDTH);
        let region = Region { outline: area.outline.clone(), holes: area.cutouts.clone() };
        Some(CopperArea {
            area,
            net: net.as_ref(),
            priority: *priority,
            fill,
            clearance: Clearance { own: None, usual: of_class.max(fill.clearance.nm()) },
            bounds: Bounds::of(area.outline.iter().copied())?,
            outline: RegionMap::new(&[region]),
            min_width,
            half: min_width / 2 - TOLERANCE,
        })
    });
    areas.collect()
}

pub fn keepouts<'a>(ground: &Ground<'a>) -> Vec<Keepout<'a>> {
    let own = ground.board.areas.iter().filter(|area| forbids_areas(&area.kind)).map(|area| Keepout {
        layers: area.layers,
        outline: Cow::Borrowed(&area.outline),
        holes: &area.cutouts,
    });
    let of_footprints = ground.footprints.iter().flat_map(|placed| {
        let frame = placed.frame();
        placed.footprint.keepouts.iter().filter(|keepout| keepout.forbids.areas).map(move |keepout| Keepout {
            layers: placed.layers(keepout.layers),
            outline: keepout.outline.iter().map(|corner| frame.point(*corner)).collect(),
            holes: &[],
        })
    });
    own.chain(of_footprints).collect()
}

fn forbids_areas(kind: &AreaKind) -> bool {
    matches!(kind, AreaKind::Keepout { forbids } if forbids.areas)
}

impl<'a> CopperArea<'a> {
    /// `higher` are the areas on this layer that come first, with their copper.
    pub fn job(
        &'a self,
        layer: CopperLayer,
        ground: &Ground<'a>,
        keepouts: &'a [Keepout<'a>],
        higher: &'a [(&'a CopperArea<'a>, Arc<FilledArea>)],
    ) -> Job<'a> {
        let mut job = Job {
            outline: &self.area.outline,
            board: None,
            min_width: self.min_width,
            half: self.half,
            obstacles: Vec::new(),
            surfaces: Vec::new(),
            first: Vec::new(),
            gaps: Vec::new(),
            spokes: Vec::new(),
            drills: Vec::new(),
        };
        self.add_copper(layer, ground, &mut job);
        self.add_holes(layer, ground, &mut job);
        self.add_edges(ground, &mut job);
        for keepout in keepouts.iter().filter(|keepout| keepout.layers.contains(Layer::Copper(layer))) {
            let outline = Cow::Borrowed(&*keepout.outline);
            self.add_surface(Surface { outline, holes: keepout.holes, radius: self.half }, &mut job);
        }
        for (other, filled) in higher {
            self.add_higher(other, filled, ground, &mut job);
        }
        job
    }

    fn add_copper(&self, layer: CopperLayer, ground: &Ground<'a>, job: &mut Job<'a>) {
        for shape in ground.copper.near(layer, self.within_reach(ground)) {
            if self.net.is_none() || shape.net.as_ref() != self.net {
                if !self.is_tied_to(shape) {
                    let radius = ground.copper.needed(self.clearance, shape.clearance) + MARGIN + self.half;
                    self.add_patches(shape, radius, &mut job.obstacles);
                }
            } else if let BoardItem::Pad { owner, index } = shape.item
                && let Some(placed) = ground.footprints.iter().find(|placed| placed.owner == owner)
                && let Some(pad) = placed.pad(index)
            {
                self.add_own_pad(shape, &pad, job);
            }
        }
    }

    fn add_own_pad(&self, shape: &'a CopperShape, placed: &PlacedPad, job: &mut Job<'a>) {
        let rules = &placed.pad.rules;
        let has_spokes = match rules.area.unwrap_or(self.fill.pads) {
            AreaJoin::Solid => return,
            AreaJoin::None => return self.add_patches(shape, self.fill.clearance.nm() + self.half, &mut job.obstacles),
            AreaJoin::Spokes => true,
            AreaJoin::SpokesForHoles => placed.pad.kind == PadKind::Through,
        };
        let is_touched =
            shape.patches.iter().any(|patch| !self.outline.touched_by(&patch.core, patch.radius).is_empty());
        if has_spokes && is_touched {
            let gap = rules.spoke_gap.unwrap_or(self.fill.spoke_gap).nm();
            let own_width = rules.spoke_width.map(|width| width.nm().max(self.min_width));
            let width = own_width.unwrap_or(self.fill.spoke_width.nm());
            self.add_patches(shape, gap + self.half, &mut job.gaps);
            job.spokes.extend(spokes(placed, width, gap, self.min_width, self.half));
            if let Some(Patch { core, radius }) = placed.hole.clone() {
                job.drills.push(Obstacle { core: Cow::Owned(core), radius });
            }
        }
    }

    fn add_holes(&self, layer: CopperLayer, ground: &Ground<'a>, job: &mut Job<'a>) {
        for hole in ground.copper.holes_near(self.within_reach(ground)) {
            let is_own = hole.is_plated && self.net.is_some() && hole.net.as_ref() == self.net;
            if !is_own && hole.layers.contains(Layer::Copper(layer)) {
                let radius = ground.copper.needed_to_hole(self.clearance, hole) + MARGIN + self.half;
                self.add_core(&hole.patch.core, hole.patch.radius + radius, &mut job.obstacles);
            }
        }
    }

    fn add_edges(&self, ground: &Ground<'a>, job: &mut Job<'a>) {
        for cutout in &self.area.cutouts {
            self.add_core(cutout, self.half, &mut job.obstacles);
        }
        let Outline::Closed { edge, cutouts } = ground.outline else { return };
        let radius = ground.board.rules.minimum.copper_to_edge.nm() + MARGIN + self.half;
        job.board = Some(edge);
        for (from, to) in edge.iter().zip(edge.iter().cycle().skip(1)) {
            let line = Obstacle { core: Cow::Owned(vec![*from, *to]), radius };
            self.add(line, &mut job.obstacles);
        }
        for cutout in cutouts {
            self.add_core(cutout, radius, &mut job.obstacles);
        }
    }

    fn add_higher(&self, other: &CopperArea, filled: &'a FilledArea, ground: &Ground<'a>, job: &mut Job<'a>) {
        if self.net.is_some() && self.net == other.net {
            if other.priority > self.priority {
                job.first.extend(filled.pieces.iter().filter(|piece| self.is_near(&piece.outline, 0)));
            }
            return;
        }
        let needed = ground.copper.needed(self.clearance, other.clearance);
        for piece in &filled.pieces {
            let outline = Cow::Borrowed(&*piece.outline);
            self.add_surface(Surface { outline, holes: &piece.holes, radius: needed + MARGIN + self.half }, job);
        }
    }

    /// Whether a footprint joins this net with others there on purpose.
    fn is_tied_to(&self, shape: &CopperShape) -> bool {
        let is_drawn = matches!(shape.item, BoardItem::Footprint(_));
        is_drawn && self.net.is_some_and(|net| shape.tied.contains(net))
    }

    fn add_patches(&self, shape: &'a CopperShape, by: i64, into: &mut Vec<Obstacle<'a>>) {
        if let Some(corners) = &shape.text_box {
            return self.add_core(corners, by, into);
        }
        shape.patches.iter().for_each(|patch| self.add_core(&patch.core, patch.radius + by, into));
    }

    fn add_core(&self, core: &'a [Point], radius: i64, into: &mut Vec<Obstacle<'a>>) {
        self.add(Obstacle { core: Cow::Borrowed(core), radius }, into);
    }

    /// Leaves out what is too far away to change anything.
    fn add(&self, obstacle: Obstacle<'a>, into: &mut Vec<Obstacle<'a>>) {
        if self.is_near(&obstacle.core, obstacle.radius) {
            into.push(obstacle);
        }
    }

    fn add_surface(&self, surface: Surface<'a>, job: &mut Job<'a>) {
        if self.is_near(&surface.outline, surface.radius) {
            job.surfaces.push(surface);
        }
    }

    fn is_near(&self, core: &[Point], radius: i64) -> bool {
        let bounds = Bounds::of(core.iter().copied());
        bounds.is_some_and(|bounds| bounds.grown(radius + MAX_DEVIATION as i64).overlaps(&self.bounds))
    }

    fn within_reach(&self, ground: &Ground) -> Bounds {
        self.bounds.grown(ground.copper.reach().max(self.clearance.usual) + MARGIN + self.half + MAX_DEVIATION as i64)
    }
}

impl Job<'_> {
    pub fn mark(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.hash(&mut hasher);
        hasher.finish()
    }
}
