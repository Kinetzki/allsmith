use std::f64::consts::{FRAC_PI_2, PI};

use allsmith_doc_model::{EntityId, SketchGeometry};

use super::{Drawing, area, entities, round};
use crate::{Region, SketchError, check, free_points, profile};

fn areas(regions: &[Region]) -> Vec<Vec<f64>> {
    regions.iter().map(|region| region.loops().map(area).collect()).collect()
}

fn all_entities(regions: &[Region]) -> Vec<EntityId> {
    entities(regions.iter().flat_map(Region::loops))
}

#[test]
fn loose_curves_in_any_order_and_direction_become_one_loop() {
    let mut draw = Drawing::default();
    let bottom = draw.line([0.0, 0.0], [4.0, 0.0]);
    let left = draw.line([0.0, 0.0], [0.0, 2.0]);
    let top = draw.line([4.0, 2.0], [0.0, 2.0]);
    // Bulges outwards by a half circle of radius 1.
    let right = draw.arc([4.0, 1.0], [4.0, 0.0], [4.0, 2.0]);
    let regions = profile(&draw.done()).unwrap();
    assert_eq!(areas(&regions), [[8.0 + round(FRAC_PI_2)]]);
    assert_eq!(all_entities(&regions), [bottom, right, top, left]);
}

#[test]
fn loops_nest_into_outlines_and_holes() {
    let mut draw = Drawing::default();
    let innermost = draw.circle([0.0, 0.0], 1.0);
    let hole = draw.circle([0.0, 0.0], 2.0);
    let outer = draw.circle([0.0, 0.0], 3.0);
    let beside = draw.circle([10.0, 0.0], 1.0);
    let regions = profile(&draw.done()).unwrap();
    let disc = |radius: f64| round(PI * radius * radius);
    assert_eq!(areas(&regions), [vec![disc(1.0)], vec![disc(3.0), -disc(2.0)], vec![disc(1.0)]]);
    assert_eq!(all_entities(&regions), [innermost, outer, hole, beside]);
}

/// The point lies between the arc and its chord, where the straight pieces alone mislead.
#[test]
fn a_loop_in_the_bulge_of_an_arc_is_inside() {
    let mut draw = Drawing::default();
    draw.arc([0.0, 0.0], [5.0, 0.0], [-5.0, 0.0]);
    draw.line([-5.0, 0.0], [5.0, 0.0]);
    draw.circle([3.3, 3.3], 0.1);
    draw.circle([3.9, 3.9], 0.1);
    let regions = profile(&draw.done()).unwrap();
    let counts: Vec<usize> = regions.iter().map(|region| region.loops().count()).collect();
    assert_eq!(counts, [2, 1], "one circle is a hole of the half disc, the other lies outside");
}

/// A circle is looked up by its rightmost point, which lies here on a straight line that joins the ends of an arc.
#[test]
fn a_loop_that_starts_on_the_chord_of_an_arc_is_inside() {
    let slot = |turned: bool| {
        let mut draw = Drawing::default();
        let place = |x: f64, y: f64| if turned { [-y, x] } else { [x, y] };
        draw.line(place(-10.0, -5.0), place(10.0, -5.0));
        draw.arc(place(10.0, 0.0), place(10.0, -5.0), place(10.0, 5.0));
        draw.line(place(10.0, 5.0), place(-10.0, 5.0));
        draw.arc(place(-10.0, 0.0), place(-10.0, 5.0), place(-10.0, -5.0));
        draw
    };
    // The chords are x = 10 and x = -10, or y = 10 and y = -10 once the slot is turned.
    for (is_turned, center) in [(false, [8.0, 0.0]), (false, [-12.0, 1.0]), (true, [0.0, 10.0]), (true, [0.0, -10.0])] {
        let mut draw = slot(is_turned);
        draw.circle(center, 2.0);
        let regions = profile(&draw.done()).unwrap();
        let counts: Vec<usize> = regions.iter().map(|region| region.loops().count()).collect();
        assert_eq!(counts, [2], "a circle around {center:?}");
    }
}

#[test]
fn profiles_that_are_no_simple_loops_are_named() {
    let mut open = Drawing::default();
    open.line([0.0, 0.0], [4.0, 0.0]);
    assert_eq!(profile(&open.done()), Err(SketchError::Open { at: [0.0, 0.0] }));

    let mut fork = Drawing::default();
    for end in [[4.0, 0.0], [0.0, 4.0], [-4.0, 0.0]] {
        fork.line([0.0, 0.0], end);
    }
    assert_eq!(profile(&fork.done()), Err(SketchError::Branch { at: [0.0, 0.0] }));

    let mut only_points = Drawing::default();
    only_points.point(1.0, 1.0);
    assert_eq!(profile(&only_points.done()), Err(SketchError::NoProfile));
}

#[test]
fn construction_curves_shape_nothing() {
    let mut draw = Drawing::default();
    draw.circle([0.0, 0.0], 3.0);
    draw.line([-9.0, 0.0], [9.0, 0.0]);
    draw.0.last_mut().unwrap().construction = true;
    assert_eq!(profile(&draw.done()).unwrap().len(), 1);
}

#[test]
fn only_points_that_no_curve_uses_are_free() {
    let mut draw = Drawing::default();
    draw.circle([0.0, 0.0], 3.0);
    let free = draw.point(7.0, 8.0);
    draw.point(1.0, 1.0);
    draw.0.last_mut().unwrap().construction = true;
    assert_eq!(free_points(&draw.done()), [(free, [7.0, 8.0])]);
}

#[test]
fn broken_curves_are_refused() {
    let mut missing = Drawing::default();
    let end = missing.point(0.0, 0.0);
    missing.add(SketchGeometry::Line { start: EntityId::new(), end });
    assert_eq!(check(&missing.done()), Err(SketchError::MissingPoint));

    let mut short = Drawing::default();
    short.line([1.0, 1.0], [1.0, 1.0]);
    assert_eq!(check(&short.done()), Err(SketchError::NoLength));

    let mut uneven = Drawing::default();
    uneven.arc([0.0, 0.0], [1.0, 0.0], [0.0, 2.0]);
    assert_eq!(check(&uneven.done()), Err(SketchError::UnevenArc));
}
