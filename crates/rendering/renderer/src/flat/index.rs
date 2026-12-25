use allsmith_flat_scene::Piece;
use glam::{DVec2, DVec3, Vec2, Vec3};

use crate::spatial::Hierarchy;

type Rectangle = [Vec2; 2];

/// Finds the strokes and triangles of a piece near a place.
pub(crate) struct PieceIndex {
    strokes: Hierarchy,
    triangles: Hierarchy,
    /// How wide the triangles of each item are together, across their longer side.
    breadths: Vec<f32>,
}

impl PieceIndex {
    pub fn new(piece: &Piece) -> Self {
        let strokes: Vec<Rectangle> = piece.strokes.iter().map(around_stroke).collect();
        let triangles: Vec<Rectangle> = piece.triangles.iter().map(|corners| around(&points(piece, corners))).collect();
        Self { strokes: hierarchy(&strokes), triangles: hierarchy(&triangles), breadths: breadths(piece, &triangles) }
    }

    /// Every stroke whose drawn width comes as close to a place as `reach`, and some more.
    pub fn strokes_near(&self, place: DVec2, reach: f64, visit: impl FnMut(u32)) {
        self.strokes.each(touches(place, reach), visit);
    }

    /// Every triangle at a place, and some more.
    pub fn triangles_at(&self, place: DVec2, visit: impl FnMut(u32)) {
        self.triangles.each(touches(place, 0.0), visit);
    }

    /// Millimetres.
    pub fn breadth(&self, item: u32) -> f64 {
        self.breadths.get(item as usize).copied().map_or(0.0, f64::from)
    }
}

/// The corners of a triangle.
pub(super) fn points(piece: &Piece, corners: &[u32; 3]) -> [Vec2; 3] {
    corners.map(|corner| Vec2::from_array(piece.corners[corner as usize]))
}

fn around(points: &[Vec2]) -> Rectangle {
    points.iter().map(|point| [*point; 2]).fold(NOTHING, surround)
}

fn around_stroke([x1, y1, x2, y2, width]: &[f32; 5]) -> Rectangle {
    let [min, max] = around(&[Vec2::new(*x1, *y1), Vec2::new(*x2, *y2)]);
    let reach = width.max(0.0) / 2.0;
    [min - reach, max + reach]
}

const NOTHING: Rectangle = [Vec2::INFINITY, Vec2::NEG_INFINITY];

fn surround([a_min, a_max]: Rectangle, [b_min, b_max]: Rectangle) -> Rectangle {
    [a_min.min(b_min), a_max.max(b_max)]
}

fn hierarchy(rectangles: &[Rectangle]) -> Hierarchy {
    let boxes: Vec<[Vec3; 2]> = rectangles.iter().map(|corners| corners.map(|corner| corner.extend(0.0))).collect();
    Hierarchy::new(&boxes)
}

fn touches(place: DVec2, reach: f64) -> impl Fn(DVec3, DVec3) -> bool {
    move |min, max| place.cmpge(min.truncate() - reach).all() && place.cmple(max.truncate() + reach).all()
}

/// The area over the longer side, which unlike the shorter side of a box does not change much when a pad is turned.
fn breadths(piece: &Piece, triangles: &[Rectangle]) -> Vec<f32> {
    let mut items = vec![(NOTHING, 0.0); piece.items.len()];
    for ((corners, rectangle), [item]) in piece.triangles.iter().zip(triangles).zip(&piece.triangle_items) {
        if let Some((extent, area)) = items.get_mut(*item as usize) {
            let [a, b, c] = points(piece, corners);
            *extent = surround(*extent, *rectangle);
            *area += (b - a).perp_dot(c - a).abs() / 2.0;
        }
    }
    items.iter().map(|([min, max], area)| if *area > 0.0 { area / (max - min).max_element() } else { 0.0 }).collect()
}
