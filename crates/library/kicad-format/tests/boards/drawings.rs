//! Lines and shapes that are drawn on a board.

use allsmith_electronics_model::{BoardOutline, Bounds, CopperLayer, Layer, LayerDrawing, Shape, Side};

use super::support::{length, mm, net, read};

fn drawings(contents: &str) -> Vec<LayerDrawing> {
    let read = read(contents);
    assert_eq!(read.left_out, [], "{contents}");
    read.board.drawings.iter().map(|item| item.drawing.clone()).collect()
}

#[test]
fn shapes_lie_where_they_did() {
    let lines = |points: &[(f64, f64)]| Shape::Lines { points: points.iter().map(|(x, y)| mm(*x, *y)).collect() };
    let cases = [
        ("(gr_line (start 101 99) (end 103 98)", lines(&[(1.0, 1.0), (3.0, 2.0)])),
        (
            "(gr_arc (start 101 99) (mid 102 98) (end 103 99)",
            Shape::Arc { start: mm(1.0, 1.0), middle: mm(2.0, 2.0), end: mm(3.0, 1.0) },
        ),
        // One that ends where it starts goes around once.
        (
            "(gr_arc (start 101 99) (mid 103 99) (end 101 99)",
            Shape::Circle { center: mm(2.0, 1.0), radius: length(1.0) },
        ),
        ("(gr_circle (center 105 95) (end 108 91)", Shape::Circle { center: mm(5.0, 5.0), radius: length(5.0) }),
        ("(gr_circle (center 105 95) (end 105 95)", lines(&[(5.0, 5.0), (5.0, 5.0)])),
        ("(gr_rect (start 101 99) (end 104 97)", Shape::Rectangle { from: mm(1.0, 1.0), to: mm(4.0, 3.0) }),
        (
            "(gr_poly (pts (xy 101 99) (xy 102 99) (xy 102 97))",
            Shape::Polygon { points: vec![mm(1.0, 1.0), mm(2.0, 1.0), mm(2.0, 3.0)] },
        ),
        (
            "(gr_curve (pts (xy 101 99) (xy 102 98) (xy 103 98) (xy 104 99))",
            Shape::Curve { points: [mm(1.0, 1.0), mm(2.0, 2.0), mm(3.0, 2.0), mm(4.0, 1.0)] },
        ),
    ];
    for (drawn, shape) in cases {
        let found = drawings(&format!("{drawn} (stroke (width 0.2)) (fill no) (layer \"F.SilkS\"))"));
        let layer = Layer::Print(Side::Front);
        assert_eq!(found, [LayerDrawing { layer, shape, width: length(0.2), filled: false }], "{drawn}");
    }
}

#[test]
fn shapes_are_as_wide_and_as_full_as_kicad_draws_them() {
    let circle = "gr_circle (center 105 95) (end 106 95)";
    let polygon = "gr_poly (pts (xy 101 99) (xy 102 99) (xy 102 97))";
    let line = "gr_line (start 101 99) (end 103 98)";
    let cases = [
        (circle, "(stroke (width 0.2)) (fill yes)", 0.2, true),
        (circle, "(stroke (width 0)) (fill yes)", 0.0, true),
        (circle, "(stroke (width 0)) (fill no)", 0.1, false),
        // Files that say nothing about it mean a disc when there is no line.
        (circle, "(width 0.2)", 0.2, false),
        (circle, "(width 0)", 0.0, true),
        (polygon, "(width 0.2)", 0.2, true),
        (polygon, "(width 0.2) (fill none)", 0.2, false),
        (polygon, "(stroke (width 0)) (fill solid)", 0.0, true),
        (line, "(width 0)", 0.1, false),
        (line, "(width 0.2) (fill yes)", 0.2, false),
    ];
    for (shape, look, width, filled) in cases {
        let found = drawings(&format!("({shape} {look} (layer \"F.SilkS\"))"));
        assert_eq!((found[0].width, found[0].filled), (length(width), filled), "{shape} {look}");
    }
}

#[test]
fn round_corners_become_part_of_the_outline() {
    let found = drawings(
        "(gr_rect (start 101 99) (end 105 96) (radius 0.5) (stroke (width 0.1)) (fill yes) (layer \"F.SilkS\"))",
    );
    let Shape::Polygon { points } = &found[0].shape else { panic!("{found:?}") };
    let bounds = Bounds::of(points.iter().copied()).unwrap();
    assert_eq!((bounds.min, bounds.max), (mm(1.0, 1.0), mm(5.0, 4.0)));
    // A corner loses a square of 0.5 mm except for a quarter of a circle: 0.0537 mm² each.
    let sides = points.iter().zip(points.iter().cycle().skip(1));
    let surface = sides.map(|(a, b)| a.mm()[0] * b.mm()[1] - b.mm()[0] * a.mm()[1]).sum::<f64>().abs() / 2.0;
    assert!((11.770..11.786).contains(&surface), "{surface}");
}

#[test]
fn a_shape_on_several_layers_is_drawn_on_each() {
    let read = read(
        "(setup (pad_to_mask_clearance 0.05))
        (gr_line (start 101 99) (end 103 98) (stroke (width 0.2)) (layers \"B.Cu\" \"B.Mask\") (net \"GND\"))
        (gr_line (start 101 99) (end 103 98) (stroke (width 0.2)) (layers \"F.Cu\" \"F.Mask\") (solder_mask_margin 0.1))
        (gr_line (start 101 99) (end 103 98) (stroke (width 0.2)) (layer \"F.Mask\"))",
    );
    let found: Vec<_> =
        read.board.drawings.iter().map(|item| (item.drawing.layer, item.drawing.width, item.net.clone())).collect();
    let expected = [
        (Layer::Copper(CopperLayer::BACK), length(0.2), net("GND")),
        // An opening over copper has a margin, and is on no net.
        (Layer::Mask(Side::Back), length(0.3), None),
        (Layer::Copper(CopperLayer::FRONT), length(0.2), None),
        (Layer::Mask(Side::Front), length(0.4), None),
        (Layer::Mask(Side::Front), length(0.2), None),
    ];
    assert_eq!(found, expected);
    assert_eq!(read.left_out, []);
}

/// Even those with a filling, which KiCad ignores there. Texts cut nothing.
#[test]
fn shapes_on_the_edge_are_no_drawings() {
    let read = read(
        "(gr_poly (pts (xy 101 99) (xy 109 99) (xy 109 91)) (stroke (width 0.5)) (fill yes) (layer \"Edge.Cuts\"))
        (gr_text \"x\" (at 110 90) (layer \"Edge.Cuts\") (effects (font (size 1 1) (thickness 0.15))))",
    );
    let shapes = vec![Shape::Polygon { points: vec![mm(1.0, 1.0), mm(9.0, 1.0), mm(9.0, 9.0)] }];
    assert_eq!(read.board.outline, BoardOutline::Own { shapes });
    assert_eq!((read.board.drawings.len(), read.board.texts.len(), read.left_out.len()), (0, 1, 0));
    assert_eq!(read.board.texts[0].text.layer, Layer::Edge);
}
