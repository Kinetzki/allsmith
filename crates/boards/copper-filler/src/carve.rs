//! Cuts everything out of an area that it keeps away from.

use allsmith_copper_geometry::RegionMap;
use allsmith_electronics_model::{Bounds, MAX_DEVIATION, Point, Region, turn_inside};
use i_overlay::{
    core::{
        fill_rule::FillRule,
        overlay::{IntOverlayOptions, Overlay, ShapeType},
        overlay_rule::OverlayRule,
        simplify::Simplify,
    },
    i_float::int::angle::Angle,
    i_shape::int::shape::{IntContour, IntShapes},
    mesh::int::{
        arc::ArcOptions,
        style::{IntLineJoin, IntOutlineStyle},
    },
};

use crate::{
    contours::{around, counterclockwise, path, region, twice_the_area},
    job::{Job, MARGIN, Surface},
    spokes::Spoke,
};

/// How far corners may lie inside of a round edge that others are measured from. Less than the margin on every distance.
const FINE: f64 = 0.8 * MARGIN as f64;

/// In an order that depends on nothing but the job. None when the area's outline crosses itself or has no room.
pub fn carve(job: &Job) -> Vec<Region> {
    let own = counterclockwise(job.outline);
    if crosses_itself(job.outline) {
        return Vec::new();
    }
    let mut knife = Knife(Overlay::new_custom(0, IntOverlayOptions::ogc(), Default::default()));
    let allowed = match job.board {
        Some(edge) => knife.cut(OverlayRule::Intersect, [&own], [&counterclockwise(edge)]),
        None => vec![vec![own]],
    };
    let mut taken = Vec::new();
    for (from, to) in job.outline.iter().zip(job.outline.iter().cycle().skip(1)) {
        around(&[*from, *to], job.half, &mut taken);
    }
    for obstacle in &job.obstacles {
        around(&obstacle.core, obstacle.radius, &mut taken);
    }
    for surface in &job.surfaces {
        taken.extend(knife.around(surface).into_iter().flatten());
    }
    let free = knife.cut(OverlayRule::Difference, allowed.iter().flatten(), &taken);
    let mut gaps = Vec::new();
    for gap in &job.gaps {
        around(&gap.core, gap.radius, &mut gaps);
    }
    let mut narrow = knife.cut(OverlayRule::Difference, free.iter().flatten(), &gaps);
    let spokes: Vec<_> = joined(&job.spokes, &narrow, job.half).map(|spoke| counterclockwise(&spoke.narrow)).collect();
    narrow.extend(knife.cut(OverlayRule::Intersect, &spokes, free.iter().flatten()));

    let wide = knife.0.outline(&narrow, &round(job.half, MAX_DEVIATION)).into_iter().map(region);
    let is_large = |piece: &Region| {
        let bounds = Bounds::of(piece.outline.iter().copied());
        bounds.is_some_and(|bounds| bounds.width().max(bounds.height()) - 2 * job.half >= job.min_width)
    };
    let mut pieces: Vec<Region> = wide.filter(is_large).collect();
    let mut taken: Vec<_> = job.first.iter().flat_map(|piece| piece.rings()).map(path).collect();
    for drill in &job.drills {
        around(&drill.core, drill.radius, &mut taken);
    }
    if !taken.is_empty() {
        let own: Vec<_> = pieces.iter().flat_map(Region::rings).map(path).collect();
        let left = knife.cut(OverlayRule::Difference, &own, &taken).into_iter().map(region);
        pieces = left.filter(|piece| !is_left_by_rounding(piece)).collect();
    }
    pieces.sort_unstable_by(|a, b| a.outline.cmp(&b.outline));
    pieces
}

/// Where the edges of two areas run along each other. As in KiCad, a speck does not count either.
fn is_left_by_rounding(piece: &Region) -> bool {
    let along: f64 = piece.rings().map(length).sum();
    piece.area() * 1e12 < (MAX_DEVIATION * MAX_DEVIATION).max(along / 2.0 * MARGIN as f64)
}

struct Knife(Overlay<i64>);

impl Knife {
    fn cut<'p>(
        &mut self,
        rule: OverlayRule,
        subject: impl IntoIterator<Item = &'p IntContour<i64>>,
        clip: impl IntoIterator<Item = &'p IntContour<i64>>,
    ) -> IntShapes<i64> {
        self.0.clear();
        subject.into_iter().for_each(|contour| self.0.add_contour(contour, ShapeType::Subject));
        clip.into_iter().for_each(|contour| self.0.add_contour(contour, ShapeType::Clip));
        self.0.overlay(rule, FillRule::NonZero)
    }

    fn around(&mut self, surface: &Surface) -> IntShapes<i64> {
        let holes: Vec<_> = surface.holes.iter().map(|hole| counterclockwise(hole)).collect();
        let shapes = self.cut(OverlayRule::Difference, [&counterclockwise(&surface.outline)], &holes);
        self.0.outline(&shapes, &round(surface.radius, FINE))
    }
}

/// Moves the edges of a surface outwards and rounds its corners.
fn round(by: i64, deviation: f64) -> IntOutlineStyle<i64> {
    let step = Angle::from_radians(turn_inside(by as f64, deviation)).unwrap_or_default();
    let options = ArcOptions { max_step: step, ..ArcOptions::default() };
    IntOutlineStyle::new(by).line_join(IntLineJoin::Round(options))
}

/// Then parts of it are encircled twice or the other way round, and the sizes differ by more than rounding does.
fn crosses_itself(outline: &[Point]) -> bool {
    let united = path(outline).simplify(FillRule::NonZero, IntOverlayOptions::ogc());
    let size: f64 = united.into_iter().map(|shape| region(shape).area() * 1e12).sum();
    (size - twice_the_area(outline).unsigned_abs() as f64 / 2.0).abs() > length(outline)
}

fn length(ring: &[Point]) -> f64 {
    ring.iter().zip(ring.iter().cycle().skip(1)).map(|(from, to)| from.distance(*to)).sum()
}

/// The spokes that lead to copper: that of the area, or the spoke of another pad.
fn joined<'j>(spokes: &'j [Spoke], narrow: &IntShapes<i64>, half: i64) -> impl Iterator<Item = &'j Spoke> {
    let regions: Vec<_> = narrow.iter().cloned().map(region).collect();
    let copper = RegionMap::new(&regions);
    let longest = spokes.iter().map(Spoke::length).max().unwrap_or(0);
    let mut sorted: Vec<&Spoke> = spokes.iter().collect();
    sorted.sort_unstable_by_key(|spoke| spoke.tip);
    let meets_another = move |spoke: &Spoke| {
        let x = spoke.tip.x;
        let near = &sorted[sorted.partition_point(|other| other.tip.x < x - longest)..];
        near.iter().take_while(|other| other.tip.x <= x + longest).any(|other| *other != spoke && other.meets(spoke))
    };
    let slack = MAX_DEVIATION as i64;
    spokes.iter().filter(move |spoke| !copper.touched_by(&[spoke.tip], half + slack).is_empty() || meets_another(spoke))
}
