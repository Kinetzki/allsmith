//! T-DSN-01: the board that everything lies on.

use allsmith_copper_geometry::testing::{NET, Scene, long, mm, points, rectangle, round, surface_pad};
use allsmith_electronics_model::Side;
use allsmith_electronics_state::Outline;
use allsmith_specctra::{WriteError, write};

use crate::support::{board, file, input, state};

#[test]
fn t_dsn_01_the_file_has_the_outline_and_the_layers_in_their_order() {
    for (count, expected) in [(2, vec!["L1", "L2"]), (4, vec!["L1", "L2", "L3", "L4"])] {
        let file = file(&board(count), &[]);
        let expected: Vec<_> = expected.iter().map(|name| format!("layer {name} (type signal)")).collect();
        assert_eq!(file.texts("structure layer"), expected);
        let boundary = file.one("structure boundary path").to_string();
        assert_eq!(boundary, "path pcb 0 -20000 -15000 20000 -15000 20000 15000 -20000 15000");
    }
}

#[test]
fn t_dsn_01_places_are_seen_from_the_middle_of_the_board() {
    let mut scene = Scene::new(2);
    scene.edge(&rectangle([100.0, 50.0], [140.0, 80.0]), &[]);
    scene.track("F.Cu", [110.0, 60.0], [121.23456, 65.0]);
    // The middle is at 120, 65. The files count in steps of a tenth of a micrometre.
    let wire = file(&scene, &[NET]).one("wiring wire path").to_string();
    assert_eq!(wire, "path L1 200 -10000 -5000 1234.6 0");
}

#[test]
fn t_dsn_01_copper_keeps_away_from_the_edge_and_from_cut_outs() {
    let hole = rectangle([-5.0, -4.0], [-3.0, -2.0]);
    let mut scene = board(2);
    scene.edge(&rectangle([-20.0, -15.0], [20.0, 15.0]), &[&hole]);
    scene.board.rules.minimum.copper_to_edge = long(0.4);
    scene.track("F.Cu", [0.0, 0.0], [5.0, 0.0]);
    let file = file(&scene, &[NET]);
    let cutout = file.one("structure keepout");
    assert_eq!((cutout.one("polygon").word(1), cutout.corners()), ("signal", points(&hole)));
    let (_, new_via) = file.via_of("N1");
    for edge in [file.one("structure boundary").distance(), cutout.distance()] {
        for copper in [file.class_of("N1").distance(), file.one("wiring wire").distance(), new_via] {
            assert_eq!(file.apart(edge, copper), long(0.4));
        }
    }
}

#[test]
fn what_lies_wholly_beside_the_board_is_not_in_the_file() {
    let mut scene = board(2);
    let beside = [("a pad", 21.0, 0), ("a pad that reaches onto the board", 20.4, 1)];
    for (name, x, count) in beside {
        scene.footprints.clear();
        scene.pad(surface_pad(round(1.0)), [x, 0.0], Side::Front);
        assert_eq!(file(&scene, &[NET]).all("placement component").len(), count, "{name}");
    }
}

#[test]
fn a_board_without_an_outline_is_refused() {
    let mut scene = board(2);
    let reasons = [
        (Outline::Missing { reason: "it is open at 3, 4".into() }, "it is open at 3, 4"),
        (Outline::Closed { edge: Vec::new(), cutouts: Vec::new() }, "it has no corners"),
    ];
    for (outline, reason) in reasons {
        scene.outline = outline;
        let result = write(&state(&scene, Vec::new()), &scene.copper(), None);
        assert_eq!(result.unwrap_err(), WriteError::NoOutline { reason: reason.into() });
    }
}

#[test]
fn the_same_board_gives_the_same_bytes() {
    let mut scene = board(4);
    for (index, net) in ["C", "A", "B", "D"].into_iter().enumerate() {
        let x = index as f64;
        scene.pad_of(net, surface_pad(round(0.5)), [x, 0.0], Side::Front);
        scene.pad_of(net, surface_pad(round(0.6)), [x, 5.0], Side::Back);
        scene.track_of(net, "In1.Cu", mm(x, 1.0), mm(x, 4.0));
        scene.area_of(net, &["In2.Cu"], &rectangle([x, -5.0], [x + 0.5, -4.0]));
    }
    let nets = ["D", "B", "A"];
    assert_eq!(input(&scene, &nets).file, input(&scene, &nets).file);
}
