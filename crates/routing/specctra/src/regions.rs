//! Cuts polygons out of others. All of them are in steps.

use allsmith_electronics_model::Point;
use i_triangle::i_overlay::{
    core::{
        fill_rule::FillRule,
        overlay::{IntOverlayOptions, Overlay},
        overlay_rule::OverlayRule,
    },
    i_shape::{
        int::shape::{IntContour, IntShapes},
        source::int::resource::IntShapeResource,
    },
};

use crate::grid::{Spot, spot};

/// Everything that an outline goes around, however often it crosses itself, without what the cut-outs go around. None
/// of the resulting polygons touches itself, because the router cannot take such ones apart.
pub fn region(outline: &[Point], cutouts: &[Vec<Point>], from: Point) -> IntShapes<i64> {
    let cutouts: Vec<_> = cutouts.iter().map(|cutout| counterclockwise(cutout, from)).collect();
    without(&counterclockwise(outline, from), &cutouts)
}

pub fn without(
    region: &(impl IntShapeResource<i64> + ?Sized),
    others: &(impl IntShapeResource<i64> + ?Sized),
) -> IntShapes<i64> {
    Overlay::from_subj_and_clip_custom(region, others, IntOverlayOptions::ogc(), Default::default())
        .overlay(OverlayRule::Difference, FillRule::NonZero)
}

/// Otherwise two that overlap could cancel each other out.
fn counterclockwise(corners: &[Point], from: Point) -> IntContour<i64> {
    let mut corners: IntContour<i64> = corners.iter().map(|corner| spot(*corner, from)).collect();
    if twice_the_area(&corners) < 0 {
        corners.reverse();
    }
    corners
}

/// Above zero when the corners run counterclockwise.
pub fn twice_the_area(corners: &[Spot]) -> i128 {
    let next = corners.iter().cycle().skip(1);
    corners.iter().zip(next).map(|(a, b)| i128::from(a.x) * i128::from(b.y) - i128::from(a.y) * i128::from(b.x)).sum()
}
