//! T-DRC-24: what nobody has looked at is named, because an empty list of problems says nothing about it.

use allsmith_board_checker::not_judged;
use allsmith_copper_geometry::testing::{Scene, rectangle};

use crate::support::{at, board, carrying};

fn told(scene: &Scene) -> Vec<String> {
    not_judged(&scene.board)
}

#[test]
fn t_drc_24_what_nobody_judged_is_named() {
    let cuts = "cuts in the ground, because on a board with two layers a net class has to ask for it";
    let mut scene = board();
    assert_eq!(told(&scene), Vec::<String>::new(), "there is nothing on it");
    scene.track("F.Cu", [10.0, 10.0], [30.0, 10.0]);
    assert_eq!(told(&scene), ["currents, because no net class has one", cuts]);
    carrying(&mut scene, 1.0);
    assert_eq!(told(&scene), [cuts]);

    carrying(&mut scene, 25.0);
    for (net, y) in [("A", 20.0), ("B", 30.0), ("C", 40.0), ("D", 50.0), ("E", 60.0), ("F", 70.0)] {
        scene.track_of(net, "F.Cu", at(10.0, y), at(30.0, y));
    }
    let end = "because IPC-2152 and IPC-2221 end";
    assert_eq!(told(&scene)[0], format!("the 25 A of A, B, C, D, E and 2 other nets, {end} at 20 A"));
    scene.class(0.2, &["A", "B", "C", "D"]);
    scene.board.rules.classes[0].class.current = None;
    carrying(&mut scene, 6.0);
    assert_eq!(told(&scene), [cuts], "the tables end only on inner layers, and there are none");
    carrying(&mut scene, 12.0);
    assert_eq!(told(&scene)[0], format!("whether 10 mm are enough for the 12 A of E, F and SDA, {end} there"));
}

#[test]
fn t_drc_24_nets_that_run_through_areas_are_named() {
    let mut scene = board();
    carrying(&mut scene, 1.0);
    for net in ["GND", "VCC"] {
        scene.area_of(net, &["F.Cu"], &rectangle([1.0, 1.0], [99.0, 99.0]));
    }
    assert_eq!(told(&scene), ["narrow places in the copper areas of GND and VCC"]);
}

#[test]
fn t_drc_24_tracks_without_ground_next_to_them_are_named() {
    let mut scene = board();
    scene.board.copper_layers = 4;
    carrying(&mut scene, 1.0);
    for layer in ["F.Cu", "In2.Cu", "B.Cu"] {
        scene.track(layer, [30.0, 50.0], [70.0, 50.0]);
    }
    let nobody =
        |layers: &str| format!("cuts in the ground for tracks on {layers}, because the layers next to them have none");
    assert_eq!(told(&scene), [nobody("F.Cu, In2.Cu and B.Cu")]);
    scene.area_of("GND", &["In1.Cu"], &rectangle([1.0, 1.0], [99.0, 99.0]));
    assert_eq!(told(&scene)[1..], [nobody("B.Cu")]);
    scene.area_of("AGND", &["In2.Cu"], &rectangle([1.0, 1.0], [99.0, 99.0]));
    assert_eq!(told(&scene).len(), 1, "only the areas are left");
}
