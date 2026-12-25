use allsmith_electronics_model::*;

fn mm(x: f64, y: f64) -> Point {
    Point::try_from([x, y]).unwrap()
}

#[test]
fn a_length_survives_its_text_to_the_nanometre() {
    for nm in [1, -1, 158_750, 999_999_999, 123_456_789, 999_999_999_999_999] {
        let text = serde_json::to_string(&Length::from_nm(nm)).unwrap();
        assert_eq!(serde_json::from_str::<Length>(&text).unwrap().nm(), nm, "{text}");
    }
    assert!(Length::try_from(f64::NAN).is_err());
    assert!(Length::try_from(f64::INFINITY).is_err());
    assert!(Point::try_from([0.0, 1e300]).is_err());
}

#[test]
fn angles_stay_within_one_turn() {
    let angle = |degrees: f64| Angle::try_from(degrees).unwrap();
    assert_eq!(angle(-90.0), angle(270.0));
    assert_eq!(angle(359.999_999_9), Angle::ZERO);
    assert_eq!(angle(30.0) - angle(60.0), angle(330.0));
    assert_eq!(angle(180.0).direction(), [-1.0, 0.0]);
}

#[test]
fn the_back_is_mirrored_before_it_is_turned() {
    let pad = mm(1.0, 0.5);
    let quarter = Angle::from_degrees(90);
    assert_eq!(Frame::on_board(mm(10.0, 0.0), quarter, Side::Front).point(pad), mm(9.5, 1.0));
    assert_eq!(Frame::on_board(mm(10.0, 0.0), quarter, Side::Back).point(pad), mm(10.5, 1.0));
    assert!(Frame::on_board(Point::ORIGIN, quarter, Side::Back).is_mirrored());
}

#[test]
fn a_frame_within_a_frame_is_one_frame() {
    let outer = Frame::on_board(mm(3.0, 4.0), Angle::from_degrees(30), Side::Back);
    let inner = Frame::new(mm(1.0, 2.0), Angle::from_degrees(45));
    let point = mm(0.7, -0.3);
    assert!(outer.then(&inner).point(point).distance(outer.point(inner.point(point))) < 2.0);
}

#[test]
fn curves_stay_within_their_deviation() {
    for radius in [100_000_i64, 1_500_000, 25_000_000, 500_000_000] {
        let circle = Shape::Circle { center: Point::ORIGIN, radius: Length::from_nm(radius) };
        let path = circle.path();
        for (a, b) in path.iter().zip(path.iter().cycle().skip(1)) {
            let middle = Point::nm((a.x + b.x) / 2, (a.y + b.y) / 2);
            let deviation = radius as f64 - middle.distance(Point::ORIGIN);
            assert!((-2.0..=MAX_DEVIATION + 2.0).contains(&deviation), "{deviation}");
        }
        let bounds = Bounds::of(path).unwrap();
        assert_eq!([bounds.min, bounds.max], [Point::nm(-radius, -radius), Point::nm(radius, radius)]);
    }
    let half = Shape::Arc { start: mm(1.0, 0.0), middle: mm(0.0, 1.0), end: mm(-1.0, 0.0) };
    let fine = half.path_within(100.0);
    for pair in fine.windows(2) {
        let middle = Point::nm((pair[0].x + pair[1].x) / 2, (pair[0].y + pair[1].y) / 2);
        let deviation = 1e6 - middle.distance(Point::ORIGIN);
        assert!((-2.0..=102.0).contains(&deviation), "{deviation}");
    }
    let arc = half.path();
    assert!(fine.len() > 5 * arc.len(), "{} and {}", fine.len(), arc.len());
    assert_eq!((arc[0], arc[arc.len() - 1]), (mm(1.0, 0.0), mm(-1.0, 0.0)));
    assert!(arc.iter().all(|point| point.y >= 0 && (point.distance(Point::ORIGIN) - 1e6).abs() < 2.0));
    let straight = Shape::Arc { start: mm(0.0, 0.0), middle: mm(1.0, 0.0), end: mm(2.0, 0.0) }.path();
    assert_eq!(straight, [mm(0.0, 0.0), mm(1.0, 0.0), mm(2.0, 0.0)]);
}

#[test]
fn layers_have_the_names_kicad_gives_them() {
    let names =
        ["F.Cu", "In30.Cu", "B.Cu", "F.Adhes", "B.SilkS", "F.CrtYd", "B.Fab", "Edge.Cuts", "Eco2.User", "User.45"];
    for name in names {
        assert_eq!(name.parse::<Layer>().unwrap().to_string(), name);
    }
    for name in ["In0.Cu", "In31.Cu", "In01.Cu", "User.46", "f.cu", "", "X.SilkS"] {
        assert!(name.parse::<Layer>().is_err(), "{name}");
    }
}

#[test]
fn a_set_of_layers_is_written_as_short_as_kicad_writes_it() {
    let set = |names: &[&str]| LayerSet::from_names(names.iter().copied()).unwrap();
    assert_eq!(set(&["*.Mask", "F.Paste", "*.Cu"]).names(), ["*.Cu", "*.Mask", "F.Paste"]);
    assert_eq!(set(&["F&B.Cu"]).copper(4).collect::<Vec<_>>(), [CopperLayer::FRONT, CopperLayer::BACK]);
    assert_eq!(set(&["*.Cu", "F.Mask"]).flipped(2), set(&["*.Cu", "B.Mask"]));
    assert_eq!(set(&["*.Cu"]).copper(4).count(), 4);
    let inner = CopperLayer::inner(1).unwrap();
    assert_eq!((inner.flipped(4), inner.flipped(6)), (CopperLayer::inner(2).unwrap(), CopperLayer::inner(4).unwrap()));
    assert!(LayerSet::from_names(["Nope"]).is_err());
}

#[test]
fn a_pad_is_a_smaller_shape_grown_by_its_corners() {
    let size = Size::new(Length::from_um(1000), Length::from_um(500));
    let oval = PadShape::Oval { size }.patches();
    assert_eq!(oval, [Patch { core: vec![Point::um(-250, 0), Point::um(250, 0)], radius: 250_000 }]);
    let round = PadShape::Rounded { size, radius: Length::from_um(125) }.patches();
    assert_eq!(round[0].bounds().unwrap(), Bounds { min: Point::um(-500, -250), max: Point::um(500, 250) });
}
