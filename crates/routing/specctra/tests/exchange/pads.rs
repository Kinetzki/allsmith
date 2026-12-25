//! T-DSN-01: pads, with their copper on each layer.

use allsmith_copper_geometry::{
    distance,
    testing::{NET, Scene, footprint, long, mm, pad, placed, polygon, rectangle, round, size, surface_pad},
};
use allsmith_electronics_model::{
    LayerDrawing, Pad, PadBase, PadDrawing, PadKind, PadRules, PadShape, Patch, Point, Shape, Side,
};
use allsmith_electronics_state::PlacedFootprint;

use crate::support::{board, file};

fn through(shape: PadShape, names: &[&str]) -> Pad {
    pad(PadKind::Through, Point::ORIGIN, shape, names)
}

fn texts(words: &[&str]) -> Vec<String> {
    words.iter().map(ToString::to_string).collect()
}

#[test]
fn t_dsn_01_every_pad_has_its_copper_on_each_layer() {
    let both = ["F.Cu", "B.Cu"];
    let beside = Pad { offset: mm(0.3, 0.0), ..through(round(1.6), &both) };
    let slot = Pad { hole: Some(size(1.0, 2.0)), ..through(PadShape::Oval { size: size(2.0, 3.0) }, &both) };
    let cases = [
        (
            "a rectangle",
            surface_pad(PadShape::Rectangle { size: size(1.0, 0.5) }),
            Side::Front,
            "-5000 3000",
            texts(&["polygon L1 0 -500 -250 500 -250 500 250 -500 250"]),
            0.0,
        ),
        ("a disc on the back", surface_pad(round(0.8)), Side::Back, "-5000 3000", texts(&["circle L2 800 0 0"]), 0.0),
        (
            "an oval",
            surface_pad(PadShape::Oval { size: size(0.4, 1.2) }),
            Side::Front,
            "-5000 3000",
            texts(&["path L1 400 0 -400 0 400"]),
            0.0,
        ),
        (
            "a disc that lies beside the pad's place",
            Pad { offset: mm(0.3, 0.0), ..surface_pad(round(0.8)) },
            Side::Front,
            "-4700 3000",
            texts(&["circle L1 800 0 0"]),
            0.0,
        ),
        (
            "a pad with a hole",
            through(round(1.6), &both),
            Side::Front,
            "-5000 3000",
            texts(&["circle L1 1600 0 0", "circle L2 1600 0 0"]),
            1.0,
        ),
        (
            "a pad that lies beside its hole",
            beside,
            Side::Front,
            "-5000 3000",
            texts(&["circle L1 1600 300 0", "circle L2 1600 300 0"]),
            1.0,
        ),
        (
            "a pad with copper on the front only, whose hole conducts on the back too",
            through(round(1.6), &["F.Cu"]),
            Side::Front,
            "-5000 3000",
            texts(&["circle L1 1600 0 0", "circle L2 1000 0 0"]),
            1.0,
        ),
        (
            "a slot",
            slot,
            Side::Front,
            "-5000 3000",
            texts(&["path L1 2000 0 -500 0 500", "path L2 2000 0 -500 0 500"]),
            1.0,
        ),
    ];
    for (name, pad, side, at, shapes, hole) in cases {
        let mut scene = board(2);
        scene.pad(pad, [-5.0, 3.0], side);
        let file = file(&scene, &[NET]);
        let place = file.one("placement component place").to_string();
        assert!(place.starts_with("place C1 0 0 front 0 (lock_type position) (pin P1 "), "{name}: {place}");
        let pin = file.pin("C1-P1");
        assert_eq!((pin.at.as_str(), pin.copper.shapes, pin.copper.hole), (at, shapes, long(hole)), "{name}");
    }
}

#[test]
fn t_dsn_01_pads_stand_where_their_component_puts_them() {
    let rectangle = Pad { at: mm(1.0, 0.0), ..surface_pad(PadShape::Rectangle { size: size(1.0, 0.5) }) };
    let own = footprint(vec![rectangle, surface_pad(round(0.5))]);
    let mut scene = board(2);
    scene.footprint(placed(own, mm(-5.0, 3.0), 90, Side::Front));
    let file = file(&scene, &[NET]);
    assert_eq!(file.pins("N1"), ["C1-P1", "C1-P2"]);
    let [turned, middle] = ["C1-P1", "C1-P2"].map(|name| file.pin(name));
    assert_eq!((turned.at.as_str(), middle.at.as_str()), ("-5000 4000", "-5000 3000"));
    assert_eq!(turned.copper.shapes, ["polygon L1 0 -250 -500 250 -500 250 500 -250 500"]);
}

/// The router knows no round corners.
#[test]
fn t_dsn_01_round_corners_reach_too_far_by_no_more_than_five_micrometres() {
    let mut scene = board(2);
    scene.pad(surface_pad(PadShape::Rounded { size: size(1.0, 0.6), radius: long(0.15) }), [0.0, 0.0], Side::Front);
    let file = file(&scene, &[NET]);
    let shape = &file.pin("C1-P1").copper.shapes[0];
    let numbers: Vec<f64> = shape.split(' ').skip(3).map(|number| number.parse().unwrap()).collect();
    let corners: Vec<Point> = numbers.as_chunks::<2>().0.iter().map(|[x, y]| mm(x / 1000.0, y / 1000.0)).collect();
    let core = rectangle([-0.35, -0.15], [0.35, 0.15]).map(|[x, y]| mm(x, y));
    let core = Patch::polygon(core.to_vec());
    let next = corners.iter().cycle().skip(1);
    for (corner, next) in corners.iter().zip(next) {
        assert!(distance(&Patch::disc(*corner, 0), &core) < 155_100.0, "{corner:?}");
        assert!(distance(&Patch::line(*corner, *next, 0), &core) > 149_900.0, "{corner:?}");
    }
}

/// A pad with a dent becomes several pieces. Tracks lead to the one in its middle.
#[test]
fn t_dsn_01_a_pad_with_a_dent_is_told_in_pieces() {
    let corner = [[0.0, 0.0], [2.0, 0.0], [2.0, 1.0], [1.0, 1.0], [1.0, 2.0], [0.0, 2.0]];
    let drawing = PadDrawing { shape: polygon(&corner), width: long(0.0), filled: true };
    let shape = PadShape::Custom { base: PadBase::Circle, size: size(0.2, 0.2), drawings: vec![drawing] };
    let mut scene = board(2);
    scene.pad(surface_pad(shape), [0.0, 0.0], Side::Front);
    let file = file(&scene, &[NET]);
    let shapes = file.pin("C1-P1").copper.shapes;
    assert_eq!(shapes.iter().filter(|shape| *shape == "circle L1 200 0 0").count(), 1);
    let twice_the_area = |shape: &String| -> f64 {
        let numbers: Vec<f64> =
            shape.split(' ').skip(3).map(|number| number.parse::<f64>().unwrap() / 1000.0).collect();
        let (corners, _) = numbers.as_chunks::<2>();
        let next = corners.iter().cycle().skip(1);
        corners.iter().zip(next).map(|(a, b)| a[0] * b[1] - a[1] * b[0]).sum()
    };
    let pieces: Vec<f64> = shapes.iter().filter(|shape| shape.starts_with("polygon")).map(twice_the_area).collect();
    assert_eq!(pieces.iter().sum::<f64>(), 6.0, "three squares of one millimetre: {shapes:?}");
    assert!(pieces.len() >= 2);
}

#[test]
fn t_dsn_01_a_pad_can_have_a_distance_of_its_own() {
    let own = |clearance: f64| Pad {
        rules: PadRules { clearance: Some(long(clearance)), ..PadRules::default() },
        ..surface_pad(round(0.5))
    };
    let mut scene = board(2);
    scene.pad(surface_pad(round(0.5)), [0.0, 0.0], Side::Front);
    scene.pad(own(0.5), [5.0, 0.0], Side::Front);
    scene.pad(own(0.05), [10.0, 0.0], Side::Front);
    let file = file(&scene, &[NET]);
    let [usual, wide, narrow] = ["C1-P1", "C2-P1", "C3-P1"].map(|name| file.pin(name).distance);
    let of_net = file.class_of("N1").distance();
    let (_, new_via) = file.via_of("N1");
    for (pad, expected) in [(usual, 0.2), (wide, 0.5), (narrow, 0.05)] {
        assert_eq!((file.apart(pad, of_net), file.apart(pad, new_via)), (long(expected), long(expected)));
    }
}

/// Two pads 0.1 mm apart, with a bridge that belongs to the nets of both (A176).
fn tie(nets: [&str; 2]) -> PlacedFootprint {
    let square = |x: f64, number: &str| Pad {
        number: number.into(),
        at: mm(x, 0.0),
        ..surface_pad(PadShape::Rectangle { size: size(1.0, 1.0) })
    };
    let mut bridge = footprint(vec![square(-0.55, "1"), square(0.55, "2")]);
    bridge.net_ties.push(vec!["1".into(), "2".into()]);
    bridge.drawings.push(LayerDrawing {
        layer: "F.Cu".parse().unwrap(),
        shape: Shape::Lines { points: vec![mm(-0.55, 0.0), mm(0.55, 0.0)] },
        width: long(0.5),
        filled: false,
    });
    PlacedFootprint { nets: nets.map(|net| Some(net.into())).into(), ..placed(bridge, mm(0.0, 0.0), 0, Side::Front) }
}

#[test]
fn t_dsn_01_what_joins_nets_on_purpose_belongs_to_each_of_them() {
    let mut scene: Scene = board(2);
    scene.footprint(tie(["AGND", "GND"]));
    let both = file(&scene, &["AGND", "GND"]);
    assert_eq!((both.pins("N1"), both.pins("N2")), (vec!["C1-P1", "C1-P3"], vec!["C1-P2", "C1-P3"]));
    let bridge = both.pin("C1-P3");
    assert_eq!((bridge.at.as_str(), &*bridge.copper.shapes), ("-550 0", &["path L1 500 0 0 1100 0".to_owned()][..]));
    assert_eq!(both.all("structure keepout").len(), 0);

    // GND is not to be routed. Its pad only has to be avoided.
    let one = file(&scene, &["AGND"]);
    assert_eq!((one.pins("N1"), one.pins("N2")), (vec!["C1-P1", "C1-P3"], vec!["C1-P2"]));

    // Without any of them, the bridge is copper like any other.
    let none = file(&scene, &[]);
    assert_eq!((none.pins("N1"), none.pins("N2")), (vec!["C1-P1"], vec!["C1-P2"]));
    assert_eq!(none.all("structure keepout").len(), 1);
}
