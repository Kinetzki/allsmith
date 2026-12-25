//! T-DSN-03: what the router laid.

use std::collections::BTreeSet;

use allsmith_copper_geometry::testing::{NET, Scene, long, mm, rectangle, round, surface_pad};
use allsmith_electronics_model::{CopperLayer, Length, NetClass, NetName, Point, Side};
use allsmith_specctra::Routed;

use crate::support::{board, input, routed};

/// The net, the layer, the width and both ends.
type Laid<'a> = (&'a str, &'a str, Length, Point, Point);

fn tracks(routed: &Routed) -> Vec<(String, CopperLayer, Length, Point, Point)> {
    let tracks = routed.tracks.iter();
    tracks.map(|track| (net(track.net.as_ref()), track.layer, track.width, track.from, track.to)).collect()
}

fn vias(routed: &Routed) -> Vec<(String, Point, Length, Length)> {
    routed.vias.iter().map(|via| (net(via.net.as_ref()), via.at, via.diameter, via.hole)).collect()
}

fn net(net: Option<&NetName>) -> String {
    net.expect("the router only lays tracks of nets").to_string()
}

fn expected(tracks: &[Laid]) -> Vec<(String, CopperLayer, Length, Point, Point)> {
    let tracks = tracks.iter();
    tracks.map(|(net, layer, width, from, to)| (net.to_string(), layer.parse().unwrap(), *width, *from, *to)).collect()
}

fn two_nets() -> Scene {
    let mut scene = board(4);
    for (net, y) in [("GND", 0.0), (NET, 5.0)] {
        scene.pad_of(net, surface_pad(round(0.5)), [0.0, y], Side::Front);
        scene.pad_of(net, surface_pad(round(0.5)), [10.0, y], Side::Front);
    }
    scene.class(0.4, &["GND"]);
    let wide =
        NetClass { track_width: long(0.5), via_diameter: long(0.9), via_hole: long(0.4), ..scene.board.rules.default };
    scene.board.rules.classes[0].class = wide;
    scene
}

#[test]
fn t_dsn_03_new_tracks_and_vias_are_on_their_layers_and_nets() {
    let input = input(&two_nets(), &["GND", NET]);
    let routed = routed(
        &input,
        "(net N2
          (wire (path L1 2000 0 50000 20000 50000 30000 60000) (type protect))
          (via V2 30000 60000 (type protect))
          (wire (path L3 2000 30000 60000 30000 90000))
        )
        (net N1
          (wire (path L4 5000 -10000 -20000 0 0) (type route))
          (via V1 -10000 -20000)
        )",
    )
    .unwrap();
    let laid = [
        ("GND", "B.Cu", long(0.5), mm(-1.0, -2.0), mm(0.0, 0.0)),
        (NET, "F.Cu", long(0.2), mm(0.0, 5.0), mm(2.0, 5.0)),
        (NET, "F.Cu", long(0.2), mm(2.0, 5.0), mm(3.0, 6.0)),
        (NET, "In2.Cu", long(0.2), mm(3.0, 6.0), mm(3.0, 9.0)),
    ];
    assert_eq!(tracks(&routed), expected(&laid));
    let gnd = ("GND".to_owned(), mm(-1.0, -2.0), long(0.9), long(0.4));
    let sda = (NET.to_owned(), mm(3.0, 6.0), long(0.6), long(0.3));
    assert_eq!(vias(&routed), [gnd, sda]);
    assert!(routed.vias.iter().all(|via| (via.from, via.to) == (CopperLayer::FRONT, CopperLayer::BACK)));
    let ids: BTreeSet<_> = routed.tracks.iter().map(|track| track.id).collect();
    assert_eq!((ids.len(), routed.vias[0].id == routed.vias[1].id), (4, false));
}

#[test]
fn t_dsn_03_nothing_comes_twice() {
    let mut scene = two_nets();
    scene.track("F.Cu", [0.0, 5.0], [4.0, 5.0]);
    scene.via([4.0, 5.0], "F.Cu", "B.Cu");
    let routed = routed(
        &input(&scene, &["GND", NET]),
        "(net N2
          (wire (path L1 2000 60000 50000 80000 50000) (type protect))
          (wire (path L1 2000 60000 50000 80000 50000) (type protect))
          (wire (path L1 1000 80000 50000 60000 50000) (type protect))
          (wire (path L2 2000 60000 50000 80000 50000) (type protect))
          (wire (path L1 2000 70000 50000 70000 50000) (type protect))
          (wire (path L1 2000 40000 50000 0 50000) (type protect))
          (wire (path L1 2000 1000 1000 2000 2000) (type fix))
          (wire (polygon L4 0 0 0 10000 0 10000 10000) (window (polygon L4 0 1000 1000 2000 1000 2000 2000)))
          (via V2 60000 50000 (type protect))
          (via V2 60000 50000 (type protect))
          (via V2 40000 50000 (type protect))
          (via T1 1000 1000 (type fix))
        )",
    )
    .unwrap();
    let laid =
        [(NET, "F.Cu", long(0.2), mm(6.0, 5.0), mm(8.0, 5.0)), (NET, "In1.Cu", long(0.2), mm(6.0, 5.0), mm(8.0, 5.0))];
    assert_eq!(tracks(&routed), expected(&laid));
    assert_eq!(vias(&routed), [(NET.to_owned(), mm(6.0, 5.0), long(0.6), long(0.3))]);
}

/// A step of the file is 100 nm, so an end can come back half a step beside the middle of its pad.
#[test]
fn t_dsn_03_ends_come_back_exactly_to_where_they_belong() {
    let mut scene = board(2);
    scene.pad(surface_pad(round(0.5)), [-3.00003, 1.00004], Side::Front);
    scene.track("F.Cu", [5.12344, 0.0], [9.00001, 9.99996]);
    scene.via([-7.12346, 2.0], "F.Cu", "B.Cu");
    // Two ends so near to each other that nobody can tell which one is meant.
    scene.track("B.Cu", [2.0, -5.0], [6.0, -5.0]);
    scene.track("B.Cu", [6.00015, -5.0], [9.0, -5.0]);
    let input = input(&scene, &[NET]);
    for (name, end, expected) in [
        ("a pad", "-30000 10000", mm(-3.00003, 1.00004)),
        ("a pad, off by a step more", "-30001.4 9999.0000000000000000000000001", mm(-3.00003, 1.00004)),
        ("a via", "-71235 20000", mm(-7.12346, 2.0)),
        ("the end of a track", "90000 100000", mm(9.00001, 9.99996)),
        ("beside all of them", "-30010 10000", mm(-3.001, 1.0)),
        ("a number with many places", "12345.6700000000000000000000000001 0", mm(1.234567, 0.0)),
        ("between two ends", "60001 -50000", mm(6.0001, -5.0)),
    ] {
        let routed = routed(&input, &format!("(net N1 (wire (path L1 2000 0 0 {end}) (type protect)))")).unwrap();
        let ends = BTreeSet::from([routed.tracks[0].from, routed.tracks[0].to]);
        assert_eq!(ends, BTreeSet::from([Point::ORIGIN, expected]), "{name}");
    }
}

/// As the router leaves a pad in most of its results.
#[test]
fn t_dsn_03_a_tiny_piece_beside_the_middle_of_a_pad_is_no_track() {
    let piece = "(net N1 (wire (path L1 5000 0 0 3 3 30000 3) (type protect)))";
    let laid = [("GND", "F.Cu", long(0.5), mm(0.0, 0.0), mm(3.0, 0.0003))];
    assert_eq!(tracks(&routed(&input(&two_nets(), &["GND"]), piece).unwrap()), expected(&laid));
}

#[test]
fn t_dsn_03_widths_come_back_as_the_board_has_them() {
    let mut scene = board(2);
    scene.pad(surface_pad(round(0.5)), [0.0, 0.0], Side::Front);
    scene.board.rules.default.track_width = long(0.20325);
    scene.board.rules.minimum.track_width = long(0.12702);
    let input = input(&scene, &[NET]);
    for (width, expected) in [("2033", 0.20325), ("1271", 0.12702), ("1270", 0.12702), ("1500", 0.15)] {
        let routed = routed(&input, &format!("(net N1 (wire (path L1 {width} 0 0 10000 0)))")).unwrap();
        assert_eq!(routed.tracks[0].width, long(expected), "{width}");
    }
}

/// From 1.3 m on the router counts in whole micrometres, whatever the file has.
#[test]
fn t_dsn_03_on_a_very_large_board_more_is_taken_for_rounding() {
    for (half, expected) in [(0.6, mm(0.0015, 0.0)), (0.7, mm(0.0, 0.0))] {
        let mut scene = board(2);
        scene.edge(&rectangle([-1000.0 * half, -10.0], [1000.0 * half, 10.0]), &[]);
        scene.pad(surface_pad(round(0.5)), [0.0, 0.0], Side::Front);
        let routed = routed(&input(&scene, &[NET]), "(net N1 (wire (path L1 2000 15 0 90000 0)))").unwrap();
        assert_eq!(routed.tracks[0].from, expected, "{half} m");
    }
}

#[test]
fn t_dsn_03_a_result_without_anything_new_is_no_mistake() {
    let input = input(&two_nets(), &["GND", NET]);
    for nets in ["", "(net N1)", "(net N1) (net N2)"] {
        assert_eq!(routed(&input, nets), Ok(Routed::default()));
    }
}
