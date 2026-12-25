use allsmith_electronics_model::{
    Angle, AreaJoin, CopperLayer, Layer, LayerSet, Length, Pad, PadBase, PadDrawing, PadKind, PadRules, PadShape,
    Point, Ratio, Shape, Size,
};
use allsmith_kicad_format::read_footprint;

use crate::parts::support::{footprint, footprint_file, source};

fn um(um: i64) -> Length {
    Length::from_um(um)
}

fn size(width: i64, height: i64) -> Size {
    Size::new(um(width), um(height))
}

fn layers<'a>(names: impl IntoIterator<Item = &'a str>) -> LayerSet {
    LayerSet::from_names(names).unwrap()
}

fn pad(contents: &str) -> Pad {
    let mut pads = footprint(contents).item.part.pads;
    assert_eq!(pads.len(), 1);
    pads.remove(0)
}

/// On the front, in the middle of the footprint.
fn surface(shape: PadShape) -> Pad {
    Pad {
        number: "1".to_owned(),
        kind: PadKind::Surface,
        at: Point::ORIGIN,
        angle: Angle::ZERO,
        shape,
        offset: Point::ORIGIN,
        hole: None,
        layers: layers(["F.Cu", "F.Mask"]),
        rules: PadRules::default(),
    }
}

/// A convex outline with a round base.
fn drawn(base: i64, points: &[(i64, i64)]) -> PadShape {
    let points = points.iter().map(|(x, y)| Point::um(*x, *y)).collect();
    let drawing = PadDrawing { shape: Shape::Polygon { points }, width: Length::ZERO, filled: true };
    PadShape::Custom { base: PadBase::Circle, size: size(base, base), drawings: vec![drawing] }
}

#[test]
fn every_shape_of_pad_has_its_outline() {
    let cases = [
        ("circle (at 0 0) (size 1.5 1.5)", PadShape::Circle { diameter: um(1500) }),
        ("oval (at 0 0) (size 1 2)", PadShape::Oval { size: size(1000, 2000) }),
        ("rect (at 0 0) (size 1 2)", PadShape::Rectangle { size: size(1000, 2000) }),
        (
            "roundrect (at 0 0) (size 1 0.8) (roundrect_rratio 0.25)",
            PadShape::Rounded { size: size(1000, 800), radius: um(200) },
        ),
        ("roundrect (at 0 0) (size 1 0.8) (roundrect_rratio 0)", PadShape::Rectangle { size: size(1000, 800) }),
        // A quarter of the shorter side is cut off where the reader of the footprint sees the top left corner.
        (
            "roundrect (at 0 0) (size 2 1) (roundrect_rratio 0) (chamfer_ratio 0.25) (chamfer top_left)",
            drawn(1000, &[(-1000, -500), (1000, -500), (1000, 500), (-750, 500), (-1000, 250)]),
        ),
        (
            "rect (at 0 0) (size 2 1) (roundrect_rratio 0) (chamfer_ratio 0.5) (chamfer bottom_left bottom_right)",
            drawn(1000, &[(-1000, 0), (-500, -500), (500, -500), (1000, 0), (1000, 500), (-1000, 500)]),
        ),
        // The left side is longer than the right one by 1 mm, half of it at each end.
        (
            "trapezoid (at 0 0) (size 2 2) (rect_delta 1 0)",
            drawn(1788, &[(-1000, -1500), (1000, -500), (1000, 500), (-1000, 1500)]),
        ),
        ("trapezoid (at 0 0) (size 2 2) (rect_delta 0 0)", PadShape::Rectangle { size: size(2000, 2000) }),
    ];
    for (outline, shape) in cases {
        let read = pad(&format!("(pad \"1\" smd {outline} (layers \"F.Cu\" \"F.Mask\"))"));
        match (&read.shape, &shape) {
            // The base of a trapezoid is as large as it fits, which is no round number.
            (
                PadShape::Custom { size: base, drawings, .. },
                PadShape::Custom { size: about, drawings: expected, .. },
            ) => {
                assert_eq!(drawings, expected, "{outline}");
                assert!((base.width.nm() - about.width.nm()).abs() < 1000, "{outline}: {base:?}");
                assert_eq!(base.width, base.height);
            }
            _ => assert_eq!(read, surface(shape), "{outline}"),
        }
    }
}

#[test]
fn a_custom_pad_joins_its_base_and_everything_drawn() {
    let read = pad(r#"(pad "1" smd custom (at 0 0) (size 0.5 0.4) (layers "F.Cu" "F.Mask")
            (options (clearance outline) (anchor rect))
            (primitives
                (gr_poly (pts (xy 0 0) (xy 1 0) (xy 1 1)) (width 0.1) (fill yes))
                (gr_circle (center 0 1) (end 0 1.5) (width 0) (fill yes))
                (gr_line (start 0 0) (end 0 -2) (width 0.2))))"#);
    let drawings = vec![
        PadDrawing {
            shape: Shape::Polygon { points: vec![Point::ORIGIN, Point::um(1000, 0), Point::um(1000, -1000)] },
            width: um(100),
            filled: true,
        },
        PadDrawing {
            shape: Shape::Circle { center: Point::um(0, -1000), radius: um(500) },
            width: Length::ZERO,
            filled: true,
        },
        PadDrawing {
            shape: Shape::Lines { points: vec![Point::ORIGIN, Point::um(0, 2000)] },
            width: um(200),
            filled: false,
        },
    ];
    assert_eq!(read, surface(PadShape::Custom { base: PadBase::Rectangle, size: size(500, 400), drawings }));
}

#[test]
fn holes_and_slots_keep_their_place_below_the_copper() {
    let through = Pad {
        kind: PadKind::Through,
        layers: layers(["*.Cu", "*.Mask"]),
        ..surface(PadShape::Circle { diameter: um(2000) })
    };
    let cases = [
        ("(drill 1)", Size::square(um(1000)), Point::ORIGIN),
        ("(drill oval 0.6 1.4)", size(600, 1400), Point::ORIGIN),
        ("(drill 0.8 (offset 0.5 0.25))", Size::square(um(800)), Point::um(500, -250)),
    ];
    for (drill, hole, offset) in cases {
        let read =
            pad(&format!("(pad \"1\" thru_hole circle (at 1 2 45) (size 2 2) {drill} (layers \"*.Cu\" \"*.Mask\"))"));
        let (at, angle) = (Point::um(1000, -2000), Angle::from_degrees(45));
        assert_eq!(read, Pad { at, angle, hole: Some(hole), offset, ..through.clone() }, "{drill}");
    }
}

#[test]
fn a_flat_pad_lies_where_its_copper_is() {
    // Half a millimetre along the pad, which is turned to point upwards.
    let read = pad("(pad \"1\" smd rect (at 1 0 90) (size 1 2) (drill (offset 0.5 0)) (layers \"F.Cu\" \"F.Mask\"))");
    let expected = Pad {
        at: Point::um(1000, 500),
        angle: Angle::from_degrees(90),
        ..surface(PadShape::Rectangle { size: size(1000, 2000) })
    };
    assert_eq!(read, expected);
}

#[test]
fn pads_lie_on_the_layers_that_their_names_stand_for() {
    let inner = (1..=30).map(|number| Layer::Copper(CopperLayer::inner(number).unwrap()));
    let cases = [
        (r#""*.Cu" "*.Mask""#, LayerSet::ALL_COPPER.and(layers(["F.Mask", "B.Mask"]))),
        (r#""F&B.Cu""#, layers(["F.Cu", "B.Cu"])),
        (r#""*In.Cu""#, inner.collect()),
        (r#""B.Cu" "B.Paste""#, layers(["B.Cu", "B.Paste"])),
    ];
    for (names, expected) in cases {
        let read = pad(&format!("(pad \"\" np_thru_hole circle (at 0 0) (size 2 2) (drill 1) (layers {names}))"));
        assert_eq!(read.layers, expected, "{names}");
    }
}

#[test]
fn every_kind_of_pad_is_known() {
    let cases = [
        ("smd", PadKind::Surface, "1", None),
        ("connect", PadKind::Contact, "1", None),
        ("thru_hole", PadKind::Through, "1", Some(size(500, 500))),
        ("np_thru_hole", PadKind::Hole, "", Some(size(500, 500))),
    ];
    for (kind, expected, number, hole) in cases {
        let read = pad(&format!("(pad \"1\" {kind} circle (at 0 0) (size 1 1) (drill 0.5) (layers \"*.Cu\"))"));
        assert_eq!((read.kind, read.number.as_str(), read.hole), (expected, number, hole), "{kind}");
    }
}

#[test]
fn a_pad_can_have_rules_of_its_own() {
    let read = pad(r#"(pad "1" smd rect (at 0 0) (size 1 1) (layers "F.Cu") (clearance 0.3) (solder_mask_margin 0.05)
            (solder_paste_margin -0.1) (solder_paste_margin_ratio -0.2) (zone_connect 2) (thermal_bridge_width 0.4)
            (thermal_gap 0.5))"#);
    let expected = PadRules {
        clearance: Some(um(300)),
        mask_margin: Some(um(50)),
        paste_margin: Some(um(-100)),
        paste_ratio: Some(Ratio::try_from(-0.2).unwrap()),
        area: Some(AreaJoin::Solid),
        spoke_width: Some(um(400)),
        spoke_gap: Some(um(500)),
    };
    assert_eq!(read.rules, expected);
}

#[test]
fn a_footprint_can_set_rules_for_all_of_its_pads() {
    let part = footprint(
        r#"(clearance 0.2) (solder_mask_margin 0.1) (zone_connect 0)
            (pad "1" smd rect (at 0 0) (size 1 1) (layers "F.Cu") (solder_mask_margin 0))
            (pad "2" smd rect (at 0 0) (size 1 1) (layers "F.Cu") (zone_connect 1))"#,
    )
    .item
    .part;
    let rules = |mask_margin, area| PadRules {
        clearance: Some(um(200)),
        mask_margin: Some(mask_margin),
        area: Some(area),
        ..PadRules::default()
    };
    let read: Vec<PadRules> = part.pads.iter().map(|pad| pad.rules).collect();
    assert_eq!(read, [rules(Length::ZERO, AreaJoin::None), rules(um(100), AreaJoin::Spokes)]);
}

#[test]
fn a_zero_of_kicad_8_sets_nothing() {
    let pad = r#"(pad "1" smd rect (at 0 0) (size 1 1) (layers "F.Cu") (solder_mask_margin 0))"#;
    let file = footprint_file(pad).replace("20260206", "20240108");
    let part = read_footprint(source(&file)).unwrap().item.part;
    assert_eq!(part.pads[0].rules, PadRules::default());
}

/// It is an opening for solder paste or in the solder mask, exactly as large as it says.
#[test]
fn a_pad_without_copper_has_no_number_and_no_margins() {
    let read = pad("(solder_paste_margin -0.1) (pad \"1\" smd rect (at 0 0) (size 1 1) (layers \"F.Paste\"))");
    let rules = PadRules {
        mask_margin: Some(Length::ZERO),
        paste_margin: Some(Length::ZERO),
        paste_ratio: Some(Ratio::ZERO),
        ..PadRules::default()
    };
    assert_eq!((read.number.as_str(), read.rules), ("", rules));
}
