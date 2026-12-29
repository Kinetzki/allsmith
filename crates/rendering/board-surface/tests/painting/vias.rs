//! The holes of vias are dark dots.

use allsmith_board_surface::colors;
use allsmith_copper_geometry::testing::{size, surface_pad};
use allsmith_electronics_model::{PadShape, Side};

use crate::support::{add_pad, paint, scene, state};

const VIA: [f64; 2] = [5.0, 5.0];
/// On the ring around the hole.
const RING: [f64; 2] = [5.22, 5.0];

#[test]
fn t_surface_05_a_hole_is_seen_where_no_solder_mask_covers_it() {
    let mut scene = scene(2, [20.0, 10.0]);
    scene.board.openings.covers_vias = [false, true];
    scene.via(VIA, "F.Cu", "B.Cu");
    let [front, back] = paint(&state(scene));
    assert_eq!((front.seen(VIA), front.seen(RING)), (Some(colors::HOLE), Some(colors::BARE_COPPER)));
    assert_eq!((back.seen(VIA), back.seen(RING)), (Some(colors::GREEN_ON_COPPER), Some(colors::GREEN_ON_COPPER)));
    assert_eq!(back.area(colors::HOLE, [0.0, 0.0], [20.0, 10.0]), 0.0);
}

#[test]
fn t_surface_05_a_via_in_a_pad_is_seen_in_the_opening_of_the_pad() {
    let mut scene = scene(2, [20.0, 10.0]);
    add_pad(&mut scene, surface_pad(PadShape::Rectangle { size: size(2.0, 1.0) }), VIA, Side::Front);
    scene.via(VIA, "F.Cu", "B.Cu");
    let [front, back] = paint(&state(scene));
    assert_eq!((front.seen(VIA), front.seen([5.8, 5.0])), (Some(colors::HOLE), Some(colors::BARE_COPPER)));
    assert_eq!(back.seen(VIA), Some(colors::GREEN_ON_COPPER));
}

#[test]
fn t_surface_05_a_via_that_ends_inside_is_seen_on_one_side() {
    let mut scene = scene(4, [20.0, 10.0]);
    scene.board.openings.covers_vias = [false; 2];
    scene.via(VIA, "F.Cu", "In1.Cu");
    let [front, back] = paint(&state(scene));
    assert_eq!(front.seen(VIA), Some(colors::HOLE));
    assert_eq!(back.seen(VIA), Some(colors::GREEN));
}
