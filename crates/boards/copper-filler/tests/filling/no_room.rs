//! T-FILL-05: an area that cannot be filled is empty, and the others do not suffer.

use allsmith_copper_geometry::testing::{Scene, mm, rectangle, round, surface_pad};
use allsmith_electronics_model::Side;

use crate::support::{filled, is_copper};

#[test]
fn t_fill_05_an_area_that_cannot_be_filled_is_empty() {
    let cases = [
        ("outside the board", rectangle([50.0, 5.0], [60.0, 15.0])),
        ("on the edge of the board", rectangle([-10.0, 5.0], [0.4, 15.0])),
        ("too thin", rectangle([5.0, 5.0], [15.0, 5.2])),
    ];
    for (name, outline) in cases {
        let mut scene = Scene::new(2);
        scene.edge(&rectangle([0.0, 0.0], [40.0, 30.0]), &[]);
        scene.area(&["F.Cu"], &outline);
        scene.area(&["B.Cu"], &rectangle([5.0, 5.0], [15.0, 15.0]));
        scene.pad(surface_pad(round(1.0)), [10.0, 10.0], Side::Back);
        let [empty, other] = <[_; 2]>::try_from(filled(&scene)).unwrap();
        assert_eq!((&empty.pieces, &empty.islands), (&vec![], &vec![]), "{name}");
        assert!(is_copper(&other, mm(6.0, 6.0)), "{name}: the other one is filled");
    }
}

#[test]
fn t_fill_05_a_layer_the_board_does_not_have_is_left_out() {
    let mut scene = Scene::new(2);
    scene.area(&["F.Cu", "In1.Cu", "B.Cu"], &rectangle([0.0, 0.0], [10.0, 10.0]));
    let layers: Vec<_> = filled(&scene).iter().map(|area| area.layer.to_string()).collect();
    assert_eq!(layers, ["F.Cu", "B.Cu"]);
}
