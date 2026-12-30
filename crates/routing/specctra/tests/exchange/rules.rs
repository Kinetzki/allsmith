//! T-DSN-01: width, distance and vias of each net, and what is laid already.

use std::sync::Arc;

use allsmith_copper_geometry::testing::{NET, long, mm, round, surface_pad};
use allsmith_electronics_model::{NetClass, Side, ViaRings};

use crate::support::{board, file, input};

#[test]
fn t_dsn_01_every_net_has_the_width_the_distance_and_the_vias_of_its_class() {
    let mut scene = board(4);
    for (net, y) in [("GND", 0.0), (NET, 5.0), ("VCC", 10.0)] {
        scene.pad_of(net, surface_pad(round(0.5)), [0.0, y], Side::Front);
    }
    scene.class(0.4, &["GND", "VCC"]);
    let wide = NetClass {
        clearance: long(0.4),
        track_width: long(0.5),
        via_diameter: long(0.9),
        via_hole: long(0.4),
        ..NetClass::default()
    };
    scene.board.rules.classes[0].class = wide;
    let file = file(&scene, &["GND", NET, "VCC"]);
    let [gnd, sda, vcc] = ["N1", "N2", "N3"].map(|net| file.class_of(net));
    assert_eq!([gnd, sda, vcc].map(|class| class.one("rule width").word(1)), ["500", "200", "500"]);
    let all_layers = |width: &str| ["L1", "L2", "L3", "L4"].map(|layer| format!("circle {layer} {width} 0 0"));
    for (net, width, hole) in [("N1", "900", 0.4), ("N2", "600", 0.3), ("N3", "900", 0.4)] {
        let (via, _) = file.via_of(net);
        assert_eq!((&via.shapes[..], via.hole), (&all_layers(width)[..], long(hole)), "{net}");
    }
    // Where two classes meet, the larger distance counts (A130).
    let [gnd, sda, vcc] = ["N1", "N2", "N3"].map(|net| [file.class_of(net).distance(), file.via_of(net).1]);
    for (a, b, expected) in [(gnd, vcc, 0.4), (gnd, sda, 0.4), (sda, vcc, 0.4), (sda, sda, 0.2)] {
        for pair in [[a[0], b[0]], [a[0], b[1]], [a[1], b[0]], [a[1], b[1]]] {
            assert_eq!(file.apart(pair[0], pair[1]), long(expected), "{pair:?}");
        }
    }
}

#[test]
fn t_dsn_01_the_boards_minimums_raise_what_a_class_asks_for() {
    let mut scene = board(2);
    scene.pad(surface_pad(round(0.5)), [0.0, 0.0], Side::Front);
    scene.board.rules.default = NetClass {
        clearance: long(0.05),
        track_width: long(0.05),
        via_diameter: long(0.3),
        via_hole: long(0.2),
        ..NetClass::default()
    };
    let minimum = &mut scene.board.rules.minimum;
    (minimum.clearance, minimum.track_width) = (long(0.15), long(0.12));
    (minimum.hole, minimum.ring, minimum.via_diameter) = (long(0.3), long(0.13), long(0.5));
    let file = file(&scene, &[NET]);
    let class = file.class_of("N1");
    assert_eq!(class.one("rule width").word(1), "120");
    assert_eq!(file.apart(class.distance(), class.distance()), long(0.15));
    // A hole of 0.3 mm with 0.13 mm of copper around it.
    let (via, _) = file.via_of("N1");
    assert_eq!((via.shapes[0].as_str(), via.hole), ("circle L1 560 0 0", long(0.3)));
}

#[test]
fn t_dsn_01_laid_tracks_and_vias_are_fixed() {
    let mut scene = board(4);
    scene.track("In1.Cu", [0.0, 0.0], [5.0, 1.5]);
    Arc::make_mut(&mut scene.board.tracks[0]).width = long(0.2501);
    scene.via([5.0, 1.5], "F.Cu", "In1.Cu");
    let file = file(&scene, &[NET]);
    let wire = file.one("wiring wire");
    assert_eq!(wire.one("path").to_string(), "path L2 250.1 0 0 5000 1500");
    let via = file.one("wiring via");
    assert_eq!((via.word(2), via.word(3)), ("5000", "1500"));
    let copper = file.padstack(via.word(1));
    assert_eq!(
        (copper.shapes, copper.hole),
        (["L1", "L2"].map(|layer| format!("circle {layer} 600 0 0")).into(), long(0.3))
    );
    for piece in [wire, via] {
        assert_eq!((piece.one("net").word(1), piece.one("type").word(1)), ("N1", "fix"));
        assert_eq!(file.apart(piece.distance(), piece.distance()), long(0.2));
    }
}

/// A track that it joins to such a via gives that a ring, which has to have its place.
#[test]
fn t_dsn_01_the_router_sees_every_ring_that_a_via_can_get() {
    let mut scene = board(4);
    scene.track("F.Cu", [0.0, 0.0], [5.0, 1.5]);
    scene.via([5.0, 1.5], "F.Cu", "B.Cu");
    for nets in [&[NET][..], &["GND"]] {
        let files = [ViaRings::All, ViaRings::JoinedAndEnds, ViaRings::Joined].map(|rings| {
            scene.with_rings(rings);
            input(&scene, nets).file
        });
        assert!(files.iter().all(|file| *file == files[0]), "{nets:?}");
    }
}

/// The router passes over such tracks, but they are copper like all others.
#[test]
fn t_dsn_01_tracks_that_the_router_would_lose_become_pads() {
    let mut scene = board(2);
    scene.track("F.Cu", [1.0, 2.0], [1.0, 2.0]);
    scene.track("F.Cu", [19.0, 3.0], [25.0, 3.0]);
    let file = file(&scene, &[NET]);
    assert_eq!((file.all("wiring wire").len(), file.pins("N1")), (0, vec!["C1-P1", "C2-P1"]));
    let [short, long] = ["C1-P1", "C2-P1"].map(|name| file.pin(name));
    assert_eq!((short.at.as_str(), &short.copper.shapes[0]), ("1000 2000", &"circle L1 200 0 0".to_owned()));
    assert_eq!((long.at.as_str(), &long.copper.shapes[0]), ("19000 3000", &"path L1 200 0 0 6000 0".to_owned()));
}

/// A board can ask for another distance at every pad, but the router gets one rule for every pair of them.
#[test]
fn t_dsn_01_a_great_number_of_distances_is_rounded_up() {
    let mut scene = board(2);
    for index in 0..500 {
        let mut pad = surface_pad(round(0.02));
        pad.rules.clearance = Some(long(0.2 + 0.001 * f64::from(index)));
        scene.pad(pad, [f64::from(index % 25) - 12.0, f64::from(index / 25) - 10.0], Side::Front);
    }
    scene.track_of(NET, "B.Cu", mm(0.0, 0.0), mm(1.0, 0.0));
    let file = file(&scene, &[NET]);
    let of_net = file.class_of("N1").distance();
    let (mut classes, mut largest) = (Vec::new(), 0);
    for index in 0..500 {
        let pad = file.pin(&format!("C{}-P1", index + 1)).distance.to_owned();
        let more = file.apart(&pad, of_net) - long(0.2 + 0.001 * index as f64);
        assert!(more.nm() >= 0, "pad {index}");
        largest = largest.max(more.nm());
        classes.push(pad);
    }
    classes.sort();
    classes.dedup();
    assert!(classes.len() <= 64, "{}", classes.len());
    assert!(largest < 12_800, "{largest} nm");
}
