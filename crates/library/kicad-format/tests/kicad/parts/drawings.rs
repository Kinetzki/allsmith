//! Lines, shapes and texts. In footprints, KiCad's y points down, and in symbols up.

use allsmith_electronics_model::{
    Angle, Horizontal, Layer, LayerDrawing, LayerText, Length, Point, Shape, Side, SymbolDrawing, SymbolFill,
    SymbolText, TextPlace, TextStyle, Vertical,
};

use crate::parts::support::{footprint, symbol};

/// What KiCad draws in symbols for a width of 0.
const THIN: Length = Length::from_nm(152_400);

fn um(um: i64) -> Length {
    Length::from_um(um)
}

fn point(x: i64, y: i64) -> Point {
    Point::um(x, y)
}

#[test]
fn shapes_of_symbols_keep_their_places() {
    let cases = [
        ("(polyline (pts (xy 0 1) (xy 2 -3))", Shape::Lines { points: vec![point(0, 1000), point(2000, -3000)] }),
        (
            "(polyline (pts (xy 0 0) (xy 1 0) (xy 1 1) (xy 0 0))",
            Shape::Polygon { points: vec![Point::ORIGIN, point(1000, 0), point(1000, 1000)] },
        ),
        ("(rectangle (start -1 2) (end 3 -4)", Shape::Rectangle { from: point(-1000, 2000), to: point(3000, -4000) }),
        ("(circle (center 1 2) (radius 0.5)", Shape::Circle { center: point(1000, 2000), radius: um(500) }),
        (
            "(arc (start 0 1) (mid 1 0) (end 0 -1)",
            Shape::Arc { start: point(0, 1000), middle: point(1000, 0), end: point(0, -1000) },
        ),
        (
            "(bezier (pts (xy 0 0) (xy 1 0) (xy 2 1) (xy 3 1))",
            Shape::Curve { points: [Point::ORIGIN, point(1000, 0), point(2000, 1000), point(3000, 1000)] },
        ),
    ];
    for (drawing, shape) in cases {
        let part = symbol(&format!("(symbol \"S_1_1\" {drawing} (stroke (width 0.2)) (fill (type none))))")).item.part;
        assert_eq!(part.units[0].drawings, [SymbolDrawing { shape, width: um(200), fill: SymbolFill::None }]);
    }
}

#[test]
fn lines_and_fillings_of_symbols_are_those_that_kicad_draws() {
    let cases = [
        ("(stroke (width 0) (type default)) (fill (type none))", THIN, SymbolFill::None),
        ("(stroke (width 0.5) (type solid)) (fill (type outline))", um(500), SymbolFill::Solid),
        ("(stroke (width -1)) (fill (type background))", Length::ZERO, SymbolFill::Body),
    ];
    for (looks, width, fill) in cases {
        let reading = symbol(&format!("(symbol \"S_1_1\" (circle (center 0 0) (radius 1) {looks}))"));
        let [drawing] = reading.item.part.units[0].drawings.as_slice() else { panic!("{looks}") };
        assert_eq!((drawing.width, drawing.fill), (width, fill), "{looks}");
        assert_eq!(reading.left_out, []);
    }
}

#[test]
fn texts_of_symbols_count_their_angle_in_tenths_of_a_degree() {
    let part =
        symbol("(symbol \"S_1_1\" (text \"A{slash}~{B}\" (at 1 2 900) (effects (font (size 1.27 1.27)))))").item.part;
    let place = TextPlace {
        at: point(1000, 2000),
        angle: Angle::from_degrees(90),
        style: TextStyle::plain(um(1270), THIN),
        hidden: false,
    };
    assert_eq!(part.units[0].texts, [SymbolText { text: "A/~{B}".to_owned(), place }]);
}

#[test]
fn a_text_box_becomes_a_rectangle_and_broken_lines() {
    // With the font's own widths, "wide words" is 11 letters wide and does not fit into 8 mm beside another word.
    let part = symbol(
        r#"(symbol "S_1_1" (text_box "wide words break" (at 1 2 0) (size 10 -6) (margins 1 0.5 1 0.5)
            (stroke (width 0.2) (type solid)) (fill (type background))
            (effects (font (size 1.27 1.27)) (justify left top))))"#,
    )
    .item
    .part;
    let shape = Shape::Rectangle { from: point(1000, 2000), to: point(11_000, -4000) };
    assert_eq!(part.units[0].drawings, [SymbolDrawing { shape, width: um(200), fill: SymbolFill::Body }]);
    let style = TextStyle { horizontal: Horizontal::Left, vertical: Vertical::Top, ..TextStyle::plain(um(1270), THIN) };
    let place = TextPlace { at: point(2000, 1500), angle: Angle::ZERO, style, hidden: false };
    assert_eq!(part.units[0].texts, [SymbolText { text: "wide\nwords\nbreak".to_owned(), place }]);
}

#[test]
fn shapes_of_footprints_are_flipped_upright() {
    let cases = [
        ("(fp_line (start 0 1) (end 2 -3)", Shape::Lines { points: vec![point(0, -1000), point(2000, 3000)] }, false),
        (
            "(fp_rect (start 0 1) (end 2 3) (fill yes)",
            Shape::Rectangle { from: point(0, -1000), to: point(2000, -3000) },
            true,
        ),
        (
            "(fp_circle (center 1 1) (end 1 3) (fill no)",
            Shape::Circle { center: point(1000, -1000), radius: um(2000) },
            false,
        ),
        (
            "(fp_arc (start 0 0) (mid 1 1) (end 2 0)",
            Shape::Arc { start: Point::ORIGIN, middle: point(1000, -1000), end: point(2000, 0) },
            false,
        ),
        (
            "(fp_poly (pts (xy 0 0) (xy 1 0) (xy 1 1)) (fill yes)",
            Shape::Polygon { points: vec![Point::ORIGIN, point(1000, 0), point(1000, -1000)] },
            true,
        ),
        (
            "(fp_curve (pts (xy 0 0) (xy 1 0) (xy 2 1) (xy 3 1))",
            Shape::Curve { points: [Point::ORIGIN, point(1000, 0), point(2000, -1000), point(3000, -1000)] },
            false,
        ),
    ];
    for (drawing, shape, filled) in cases {
        let reading = footprint(&format!("{drawing} (stroke (width 0.12) (type solid)) (layer \"F.SilkS\"))"));
        let expected = LayerDrawing { layer: Layer::Print(Side::Front), shape, width: um(120), filled };
        assert_eq!(reading.item.part.drawings, [expected]);
        assert_eq!(reading.left_out, []);
    }
}

#[test]
fn a_rectangle_with_round_corners_becomes_a_polygon() {
    let drawing = "(fp_rect (start 0 0) (end 4 2) (radius 1) (stroke (width 0.1)) (fill no) (layer \"F.SilkS\"))";
    let part = footprint(drawing).item.part;
    let Shape::Polygon { points } = &part.drawings[0].shape else { panic!("{:?}", part.drawings) };
    // All of them lie on the outline of a slot that is 2 mm high.
    for point in points {
        let nearest = Point::nm(point.x.clamp(1_000_000, 3_000_000), -1_000_000);
        assert!((point.distance(nearest) - 1e6).abs() <= 1.0, "{point:?}");
    }
    assert!(points.len() > 20);
}

#[test]
fn a_line_without_width_gets_the_usual_one() {
    let width = |fill: &str| {
        let drawing =
            format!("(fp_rect (start 0 0) (end 1 1) (stroke (width 0) (type solid)) {fill} (layer \"F.Fab\"))");
        let drawing = footprint(&drawing).item.part.drawings.remove(0);
        (drawing.width, drawing.filled)
    };
    assert_eq!(width("(fill no)"), (um(100), false));
    assert_eq!(width("(fill yes)"), (Length::ZERO, true));
}

#[test]
fn an_opening_in_the_solder_mask_is_drawn_with_the_copper() {
    let part = footprint(
        "(fp_line (start 0 0) (end 1 0) (stroke (width 0.2) (type solid)) (layers \"F.Cu\" \"F.Mask\") (solder_mask_margin 0.05))",
    )
    .item
    .part;
    let drawn: Vec<_> = part.drawings.iter().map(|drawing| (drawing.layer.to_string(), drawing.width)).collect();
    assert_eq!(drawn, [("F.Cu".to_owned(), um(200)), ("F.Mask".to_owned(), um(300))]);
}

#[test]
fn texts_of_footprints_stand_upright_unless_they_are_told_not_to() {
    let cases = [
        ("(at 1 2 270)", 90),
        ("(at 1 2 270 unlocked)", 270),
        ("(at 1 2 270) (unlocked yes)", 270),
        ("(at 1 2 90)", 90),
        ("(at 1 2 91)", 271),
        ("(at 1 2)", 0),
    ];
    for (place, angle) in cases {
        let text =
            format!("(fp_text user \"Pin %R\" {place} (layer \"F.Fab\") (effects (font (size 1 1) (thickness 0.1))))");
        let part = footprint(&text).item.part;
        let place = TextPlace {
            at: point(1000, -2000),
            angle: Angle::from_degrees(angle),
            style: TextStyle::plain(um(1000), um(100)),
            hidden: false,
        };
        let expected = LayerText { layer: Layer::Body(Side::Front), text: "Pin ${REFERENCE}".to_owned(), place };
        assert_eq!(part.texts, [expected], "{text}");
    }
}

#[test]
fn a_mirrored_text_is_drawn_so_that_it_looks_the_same() {
    let text = |mirror: &str| {
        let effects = format!("(effects (font (size 1 1) (thickness 0.1)) (justify left {mirror}))");
        footprint(&format!("(fp_text user \"L\" (at 5 0) (layer \"F.SilkS\") {effects})")).item.part
    };
    let (plain, mirrored) = (text(""), text("mirror"));
    assert!(mirrored.texts.is_empty());
    let mirror = |point: &Point| Point::nm(2 * 5_000_000 - point.x, point.y);
    let strokes = plain.texts[0].patches("", "");
    let expected: Vec<Point> = strokes.iter().flat_map(|patch| patch.core.iter().map(mirror)).collect();
    let drawn: Vec<Point> = mirrored.drawings.iter().flat_map(|drawing| drawing.shape.path()).collect();
    assert!(!drawn.is_empty() && drawn.iter().all(|point| expected.contains(point)), "{drawn:?} {expected:?}");
    assert!(expected.iter().all(|point| drawn.contains(point)));
    assert!(mirrored.drawings.iter().all(|drawing| drawing.width == um(100)));
}
