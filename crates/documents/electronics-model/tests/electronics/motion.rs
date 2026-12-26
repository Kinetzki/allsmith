//! Things on a board that are moved together keep their places to each other, whatever they are.

use allsmith_electronics_model::*;

const AROUND: Point = Point::um(20_000, 10_000);

fn motions() -> Vec<Motion> {
    let turns = [0, 90, 180, 270, 45, 123].map(Angle::from_degrees);
    let by = Point::um(-3_100, 7_700);
    let both = turns.iter().flat_map(|turn| [false, true].map(|flipped| (*turn, flipped)));
    both.map(|(turn, flipped)| Motion { around: AROUND, turn, flipped, by }).collect()
}

/// The way back.
fn back(motion: &Motion) -> Motion {
    let turn = if motion.flipped { motion.turn } else { -motion.turn };
    Motion { around: motion.around + motion.by, turn, flipped: motion.flipped, by: -motion.by }
}

fn layer(name: &str) -> Layer {
    name.parse().unwrap()
}

fn is_near(a: Point, b: Point, nm: f64) -> bool {
    a.distance(b) <= nm
}

fn text(layer_name: &str, angle: i32, horizontal: Horizontal) -> BoardText {
    let style = TextStyle { horizontal, vertical: Vertical::Bottom, ..TextStyle::BOARD };
    let place = TextPlace { at: Point::um(24_000, 12_000), angle: Angle::from_degrees(angle), style, hidden: false };
    BoardText { id: MarkId::new(), text: LayerText { layer: layer(layer_name), text: "Fuse 2A".into(), place } }
}

fn drawing(layer_name: &str, shape: Shape) -> BoardDrawing {
    let drawing = LayerDrawing { layer: layer(layer_name), shape, width: Length::from_um(150), filled: false };
    BoardDrawing { id: MarkId::new(), drawing, net: None }
}

#[test]
fn points_are_turned_then_mirrored_then_moved() {
    let point = Point::um(25_000, 12_000);
    let motion = |turn: i32, flipped: bool, by: [i64; 2]| {
        Motion { around: AROUND, turn: Angle::from_degrees(turn), flipped, by: Point::um(by[0], by[1]) }.point(point)
    };
    assert_eq!(motion(0, false, [1_000, 500]), Point::um(26_000, 12_500));
    assert_eq!(motion(90, false, [0, 0]), Point::um(18_000, 15_000));
    assert_eq!(motion(0, true, [0, 0]), Point::um(15_000, 12_000));
    assert_eq!(motion(90, true, [0, 0]), Point::um(22_000, 15_000));
    assert_eq!(motion(90, true, [1_000, 0]), Point::um(23_000, 15_000));
}

#[test]
fn a_footprint_moves_with_every_point_of_it() {
    let sides = [Side::Front, Side::Back];
    for (motion, side) in motions().iter().flat_map(|motion| sides.map(|side| (motion, side))) {
        let before = Placement {
            component: ComponentId::new(),
            at: Point::um(31_300, 4_200),
            angle: Angle::from_degrees(30),
            side,
            locked: false,
            reference_text: None,
            value_text: None,
        };
        let after = motion.placement(&before);
        assert_eq!(after.side == side, !motion.flipped);
        for own in [Point::ORIGIN, Point::um(1_500, 0), Point::um(-700, 2_900)] {
            let expected = motion.point(before.frame().point(own));
            assert!(is_near(after.frame().point(own), expected, 3.0), "{motion:?} on the {side:?}: {own:?}");
        }
        let returned = back(motion).placement(&after);
        assert_eq!((returned.angle, returned.side), (before.angle, before.side));
        assert!(is_near(returned.at, before.at, 2.0));
    }
}

#[test]
fn a_shape_keeps_its_kind_and_a_turned_rectangle_becomes_a_polygon() {
    let [a, b, c, d] = [[0, 0], [4_000, 0], [4_000, 3_000], [1_000, 5_000]].map(|[x, y]| Point::um(x, y));
    let shapes = [
        Shape::Lines { points: vec![a, b, c] },
        Shape::Polygon { points: vec![a, b, c, d] },
        Shape::Rectangle { from: a, to: c },
        Shape::Circle { center: b, radius: Length::from_um(700) },
        Shape::Arc { start: a, middle: b, end: c },
        Shape::Curve { points: [a, b, c, d] },
    ];
    for (motion, shape) in motions().iter().flat_map(|motion| shapes.iter().map(move |shape| (motion, shape))) {
        let after = motion.drawing(&drawing("Dwgs.User", shape.clone()), 2).drawing.shape;
        let is_oblique = motion.turn.quarters().is_none();
        match (shape, &after) {
            (Shape::Rectangle { .. }, Shape::Polygon { .. }) => assert!(is_oblique, "{motion:?}"),
            (Shape::Rectangle { .. }, Shape::Rectangle { .. }) => assert!(!is_oblique, "{motion:?}"),
            _ => assert_eq!(std::mem::discriminant(shape), std::mem::discriminant(&after)),
        }
        // A circle always starts on the right, and a rectangle at another corner.
        if !matches!(shape, Shape::Circle { .. } | Shape::Rectangle { .. }) {
            let expected: Vec<_> = shape.path().into_iter().map(|point| motion.point(point)).collect();
            let path = after.path();
            assert_eq!(path.len(), expected.len(), "{motion:?}: {shape:?}");
            assert!(path.iter().zip(&expected).all(|(a, b)| is_near(*a, *b, 6.0)), "{motion:?}: {shape:?}");
        }
        let corners = |shape: &Shape| Bounds::of(shape.path()).unwrap();
        let expected = Bounds::of(shape.path().into_iter().map(|point| motion.point(point))).unwrap();
        let bounds = corners(&after);
        assert!(is_near(bounds.min, expected.min, 8_000.0) && is_near(bounds.max, expected.max, 8_000.0));
    }
}

#[test]
fn what_is_flipped_lies_on_the_other_side() {
    let flipped = Motion { flipped: true, ..Motion::default() };
    let line = || Shape::Lines { points: vec![Point::ORIGIN, Point::um(1_000, 0)] };
    let cases = [("F.SilkS", "B.SilkS"), ("B.Cu", "F.Cu"), ("In1.Cu", "In2.Cu"), ("Dwgs.User", "Dwgs.User")];
    for (from, to) in cases {
        assert_eq!(flipped.drawing(&drawing(from, line()), 4).drawing.layer, layer(to));
        assert_eq!(flipped.text(&text(from, 0, Horizontal::Center), 4).text.layer, layer(to));
    }
    let set = |names: &[&str]| LayerSet::from_names(names.iter().copied()).unwrap();
    let area = Area {
        id: AreaId::new(),
        name: "Ground".into(),
        layers: set(&["F.Cu", "In1.Cu"]),
        outline: vec![Point::ORIGIN, Point::um(9_000, 0), Point::um(9_000, 9_000)],
        cutouts: vec![vec![Point::um(6_000, 1_000), Point::um(7_000, 1_000), Point::um(7_000, 2_000)]],
        kind: AreaKind::Keepout { forbids: Forbidden { tracks: true, ..Forbidden::default() } },
    };
    let after = flipped.area(&area, 4);
    assert_eq!((after.layers, after.id, &after.name), (set(&["B.Cu", "In2.Cu"]), area.id, &area.name));
    assert_eq!(after.outline, [Point::ORIGIN, Point::um(-9_000, 0), Point::um(-9_000, 9_000)]);
    assert_eq!(after.cutouts, [[Point::um(-6_000, 1_000), Point::um(-7_000, 1_000), Point::um(-7_000, 2_000)]]);
    let moved = Motion { by: Point::um(500, 0), ..Motion::default() }.area(&area, 4);
    assert_eq!((moved.layers, moved.outline[0]), (area.layers, Point::um(500, 0)));
}

#[test]
fn t_elec_27_tracks_and_vias_keep_their_places_to_everything_that_moves_with_them() {
    let layer = |name: &str| name.parse::<CopperLayer>().unwrap();
    let end = Point::um(25_000, 12_000);
    let track = |name: &str| Track {
        id: TrackId::new(),
        net: Some("GND".into()),
        layer: layer(name),
        width: Length::from_um(350),
        from: Point::um(21_000, 12_000),
        to: end,
    };
    let via = |from: &str, to: &str| Via {
        id: ViaId::new(),
        net: Some("GND".into()),
        at: end,
        diameter: Length::from_um(700),
        hole: Length::from_um(300),
        from: layer(from),
        to: layer(to),
        rings: ViaRings::Joined,
    };
    let sides = [("F.Cu", "B.Cu"), ("B.Cu", "F.Cu"), ("In1.Cu", "In2.Cu")];
    let vias = [(("F.Cu", "B.Cu"), ("F.Cu", "B.Cu")), (("F.Cu", "In1.Cu"), ("In2.Cu", "B.Cu"))];
    for motion in motions() {
        for (name, other) in sides {
            let before = track(name);
            let after = motion.track(&before, 4);
            let lies_on = layer(if motion.flipped { other } else { name });
            let expected = Track { layer: lies_on, from: motion.point(before.from), to: motion.point(end), ..before };
            assert_eq!(after, expected, "{motion:?}");
        }
        for ((from, to), other) in vias {
            let before = via(from, to);
            let after = motion.via(&before, 4);
            let (from, to) = if motion.flipped { other } else { (from, to) };
            let expected = Via { at: motion.point(end), from: layer(from), to: layer(to), ..before };
            assert_eq!(after, expected, "{motion:?}");
        }
        let joined = motion.track(&track("F.Cu"), 2).to;
        assert_eq!(joined, motion.via(&via("F.Cu", "B.Cu"), 2).at, "they still meet: {motion:?}");
    }
}

#[test]
fn a_text_covers_what_the_motion_makes_of_it() {
    let layers = ["F.SilkS", "B.SilkS", "Dwgs.User"];
    let places = [Horizontal::Left, Horizontal::Center, Horizontal::Right];
    for motion in motions() {
        for (name, horizontal) in layers.iter().flat_map(|name| places.map(|horizontal| (*name, horizontal))) {
            let before = text(name, 30, horizontal);
            let after = motion.text(&before, 2);
            let expected: Vec<Vec<Point>> = {
                let patches = before.text.patches("", "");
                patches.iter().map(|patch| patch.core.iter().map(|point| motion.point(*point)).collect()).collect()
            };
            let found = after.text.patches("", "");
            assert_eq!(found.len(), expected.len());
            let around = |cores: &[Vec<Point>]| Bounds::of(cores.iter().flatten().copied()).unwrap();
            let cores: Vec<_> = found.iter().map(|patch| patch.core.clone()).collect();
            let (ours, theirs) = (around(&cores), around(&expected));
            // KiCad moves text a little against its anchor, and to the other side for the other alignment.
            let is_mirror_image = motion.flipped && layer(name).side().is_none();
            let tolerance = if is_mirror_image { 700_000.0 } else { 10.0 };
            assert!(
                is_near(ours.min, theirs.min, tolerance) && is_near(ours.max, theirs.max, tolerance),
                "{motion:?}, {horizontal:?} on {name}: {ours:?} instead of {theirs:?}"
            );
            if !is_mirror_image {
                assert!(
                    cores.iter().flatten().zip(expected.iter().flatten()).all(|(a, b)| is_near(*a, *b, 10.0)),
                    "{motion:?}, {horizontal:?} on {name}"
                );
            }
        }
    }
}

#[test]
fn a_motion_can_be_none() {
    assert!(Motion { around: AROUND, ..Motion::default() }.changes_nothing());
    assert!(motions().iter().all(|motion| !motion.changes_nothing()));
    let written = r#"{ "around": [1, 2], "turn": 90, "flipped": true, "by": [0, -1] }"#;
    let read: Motion = serde_json::from_str(written).unwrap();
    let turn = Angle::from_degrees(90);
    assert_eq!(read, Motion { around: Point::um(1_000, 2_000), turn, flipped: true, by: Point::um(0, -1_000) });
    assert!(serde_json::from_str::<Motion>(r#"{ "mirrored": true }"#).is_err());
}
