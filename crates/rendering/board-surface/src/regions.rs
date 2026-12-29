//! Works out what is seen at which place of an outer side.

use allsmith_electronics_model::{Bounds, Point};
use allsmith_flat_view::OuterSide;
use i_overlay::{
    core::{
        fill_rule::FillRule,
        overlay::{IntOverlayOptions, Overlay, ShapeType},
        overlay_rule::OverlayRule,
    },
    i_float::int::point::IntPoint,
    i_shape::int::shape::{IntContour, IntShapes},
};
use i_triangle::int::triangulator::IntTriangulator;

use crate::colors;

/// All that can be seen of a side besides the green. None of them share a place, except for printing on covered copper
/// and for holes in bare copper or bare board, which lie higher.
pub const KINDS: [Kind; 5] = [Kind::CoveredCopper, Kind::BareCopper, Kind::BareBoard, Kind::Printing, Kind::ViaHoles];

#[derive(Debug, Clone, Copy)]
pub enum Kind {
    CoveredCopper,
    BareCopper,
    BareBoard,
    Printing,
    ViaHoles,
}

impl Kind {
    fn color(self) -> [u8; 3] {
        match self {
            Self::CoveredCopper => colors::GREEN_ON_COPPER,
            Self::BareCopper => colors::BARE_COPPER,
            Self::BareBoard => colors::BOARD,
            Self::Printing => colors::PRINTING,
            Self::ViaHoles => colors::HOLE,
        }
    }

    /// Below the face of the plate, in millimetres.
    fn depth(self) -> f32 {
        match self {
            Self::CoveredCopper | Self::BareCopper | Self::BareBoard => 0.01,
            Self::Printing | Self::ViaHoles => 0.0,
        }
    }
}

type Contours = Vec<IntContour<i64>>;

/// Every place that they go around is inside, no matter how many of them do.
pub struct Outlines {
    copper: Contours,
    openings: Contours,
    printing: Contours,
    via_holes: Contours,
    /// Around everything that is not on the plate.
    outside: Contours,
}

impl Outlines {
    /// `edge` goes around the face of the plate and, the other way round, around its holes.
    pub fn new(outer: &OuterSide, edge: &[Vec<Point>]) -> Self {
        let OuterSide { copper, openings, printing, via_holes } = outer;
        let all = [copper, openings, printing, via_holes].into_iter().flatten().chain(edge).flatten().copied();
        let frame = Bounds::of(all).map(|bounds| bounds.grown(1).corners());
        let reversed = |outline: &Vec<Point>| outline.iter().rev().map(in_library).collect();
        let outside = frame.iter().map(|corners| contour(corners)).chain(edge.iter().map(reversed)).collect();
        let [copper, openings, printing, via_holes] =
            [copper, openings, printing, via_holes].map(|outlines| contours(outlines));
        Self { copper, openings, printing, via_holes, outside }
    }

    pub fn region(&self, kind: Kind) -> Region {
        let Self { copper, openings, printing, via_holes, outside } = self;
        let shapes = match kind {
            Kind::CoveredCopper => without(copper, [openings, outside]),
            Kind::BareCopper => without(&shared(copper, openings), [outside]),
            Kind::BareBoard => without(openings, [copper, outside]),
            Kind::Printing => without(printing, [openings, outside]),
            Kind::ViaHoles => without(&shared(via_holes, openings), [outside]),
        };
        Region { kind, shapes }
    }
}

fn contours(outlines: &[Vec<Point>]) -> Contours {
    outlines.iter().map(|outline| contour(outline)).collect()
}

fn contour(outline: &[Point]) -> IntContour<i64> {
    outline.iter().map(in_library).collect()
}

fn in_library(corner: &Point) -> IntPoint<i64> {
    IntPoint::new(corner.x, corner.y)
}

fn shared(one: &Contours, other: &Contours) -> Contours {
    cut(OverlayRule::Intersect, one, [other]).into_iter().flatten().collect()
}

fn without<const N: usize>(whole: &Contours, taken: [&Contours; N]) -> IntShapes<i64> {
    cut(OverlayRule::Difference, whole, taken)
}

fn cut<const N: usize>(rule: OverlayRule, subject: &Contours, clip: [&Contours; N]) -> IntShapes<i64> {
    if subject.is_empty() {
        return Vec::new();
    }
    let mut overlay = Overlay::new_custom(0, IntOverlayOptions::ogc(), Default::default());
    overlay.add_source(subject, ShapeType::Subject);
    clip.into_iter().for_each(|contours| overlay.add_source(contours, ShapeType::Clip));
    overlay.overlay(rule, FillRule::NonZero)
}

/// Where one kind is seen.
pub struct Region {
    kind: Kind,
    shapes: IntShapes<i64>,
}

/// Flat triangles of one colour.
pub struct Paint {
    pub color: [u8; 3],
    /// Below the face of the plate, in millimetres.
    pub depth: f32,
    pub corners: Vec<Point>,
    /// Counterclockwise, seen from the front.
    pub triangles: Vec<[u32; 3]>,
}

impl Region {
    /// How many it takes to fill it.
    pub fn triangles(&self) -> usize {
        // The first outline of a shape goes around it, and all others around its holes.
        let of_shape = |shape: &Contours| shape.iter().map(|contour| contour.len() + 2).sum::<usize>();
        self.shapes.iter().map(|shape| of_shape(shape).saturating_sub(4)).sum()
    }

    pub fn filled(&self) -> Paint {
        let mut triangulator = IntTriangulator::<i64, u32>::default();
        let mut paint =
            Paint { color: self.kind.color(), depth: self.kind.depth(), corners: Vec::new(), triangles: Vec::new() };
        for shape in &self.shapes {
            let first = paint.corners.len() as u32;
            let filled = triangulator.triangulate_shape(shape);
            paint.corners.extend(filled.points.iter().map(|corner| Point::nm(corner.x, corner.y)));
            let triangles = filled.indices.as_chunks().0.iter();
            paint.triangles.extend(triangles.map(|corners: &[u32; 3]| corners.map(|corner| first + corner)));
        }
        paint
    }
}
