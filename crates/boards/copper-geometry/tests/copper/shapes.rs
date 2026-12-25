use allsmith_electronics_model::{
    Angle, BoardText, Bounds, CopperLayer, Footprint, Layer, LayerDrawing, LayerText, MarkId, Pad, PadKind, PadShape,
    Point, REFERENCE, Shape, Side, TextPlace, TextStyle,
    testing::{chip, header},
};
use allsmith_electronics_state::BoardItem;

use allsmith_copper_geometry::testing::{NET, Scene, footprint, layers, long, mm, pad, placed, polygon, round, size};

fn text(layer: &str, words: &str) -> LayerText {
    let place = TextPlace { at: Point::ORIGIN, angle: Angle::ZERO, style: TextStyle::BOARD, hidden: false };
    LayerText { layer: layer.parse().unwrap(), text: words.into(), place }
}

#[test]
fn only_what_lies_on_copper_layers_is_copper() {
    let mut scene = Scene::new(2);
    let chip = placed(chip("R_0603"), mm(10.0, 10.0), 0, Side::Front);
    let header = placed(header("Pins_1x02"), mm(20.0, 10.0), 0, Side::Front);
    let mut expected = scene.footprint(chip);
    expected.extend(scene.footprint(header));
    let drawing = scene.drawing("B.Cu", polygon(&[[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]), 0.1, true);
    scene.drawing("F.SilkS", polygon(&[[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]), 0.1, true);
    let words = ["F.Cu", "F.Mask"].map(|layer| BoardText { id: MarkId::new(), text: text(layer, "A") });
    scene.board.texts = words.map(Into::into).into();
    expected.extend([drawing, BoardItem::Text(scene.board.texts[0].id)]);

    let copper = scene.copper();
    let found: Vec<_> = copper.shapes().iter().map(|shape| shape.item).collect();
    assert_eq!(found, expected);
    let [.., drawing, words] = copper.shapes() else { panic!("there are several shapes") };
    assert_eq!((drawing.net.as_ref(), drawing.layers), (Some(&NET.into()), layers(&["B.Cu"])));
    assert_eq!((words.net.as_ref(), words.layers), (None, layers(&["F.Cu"])));
}

#[test]
fn what_a_footprint_draws_on_copper_belongs_to_no_net_and_changes_sides() {
    let line = Shape::Lines { points: vec![mm(0.0, 1.0), mm(2.0, 1.0)] };
    let drawing =
        LayerDrawing { layer: Layer::Copper(CopperLayer::FRONT), shape: line, width: long(0.5), filled: false };
    let own = Footprint { drawings: vec![drawing], texts: vec![text("F.Cu", REFERENCE)], ..footprint(Vec::new()) };
    let mut scene = Scene::new(2);
    let own = placed(own, mm(10.0, 10.0), 0, Side::Back);
    let item = BoardItem::Footprint(own.owner);
    scene.footprint(own);

    let copper = scene.copper();
    let [line, words] = copper.shapes() else { panic!("a line and a text: {:?}", copper.shapes()) };
    for shape in [line, words] {
        assert_eq!((shape.item, &shape.net, shape.layers), (item, &None, layers(&["B.Cu"])));
    }
    assert_eq!(line.bounds, Bounds { min: mm(9.75, 8.75), max: mm(12.25, 9.25) });
}

#[test]
fn holes_leave_no_copper_or_a_ring() {
    let hole = |shape| pad(PadKind::Hole, Point::ORIGIN, shape, &["*.Cu", "*.Mask"]);
    let oval = |width, height| PadShape::Oval { size: size(width, height) };
    let cases = [
        ("a pad as large as the hole", hole(round(1.0)), 0),
        ("a smaller pad", hole(round(0.5)), 0),
        ("a slot", Pad { hole: Some(size(2.0, 1.0)), ..hole(oval(2.0, 1.0)) }, 0),
        ("a larger pad", hole(round(1.5)), 4),
        ("a pad that is only longer", hole(oval(2.0, 1.0)), 4),
        ("a pad beside its hole", Pad { offset: mm(0.2, 0.0), ..hole(round(1.0)) }, 4),
    ];
    for (name, pad, shapes) in cases {
        let mut scene = Scene::new(4);
        scene.pad(pad, [0.0, 0.0], Side::Front);
        assert_eq!(scene.copper().shapes().len(), shapes, "{name}");
    }
}

#[test]
fn near_finds_what_lies_there_on_that_layer() {
    let mut scene = Scene::new(4);
    let front = scene.track("F.Cu", [0.0, 0.0], [10.0, 0.0]);
    let inner = scene.track("In1.Cu", [0.0, 0.0], [10.0, 0.0]);
    let through = scene.via([10.0, 0.0], "F.Cu", "B.Cu");
    let buried = scene.via([10.0, 0.0], "In1.Cu", "In2.Cu");
    let copper = scene.copper();
    let everywhere = [[-1.0, -1.0], [11.0, 1.0]];
    let cases = [
        ("everything in front", "F.Cu", everywhere, vec![front, through]),
        ("everything inside", "In1.Cu", everywhere, vec![inner, through, buried]),
        ("everything on the back", "B.Cu", everywhere, vec![through]),
        ("within the track", "F.Cu", [[4.0, 0.0], [5.0, 0.01]], vec![front]),
        ("touching its edge", "F.Cu", [[4.0, 0.1], [5.0, 1.0]], vec![front]),
        ("beside it", "F.Cu", [[4.0, 0.101], [5.0, 1.0]], vec![]),
        ("far away", "F.Cu", [[900.0, 900.0], [901.0, 901.0]], vec![]),
    ];
    for (name, layer, [from, to], mut expected) in cases {
        let bounds = Bounds { min: mm(from[0], from[1]), max: mm(to[0], to[1]) };
        let mut found: Vec<_> = copper.near(layer.parse().unwrap(), bounds).map(|shape| shape.item).collect();
        found.sort();
        expected.sort();
        assert_eq!(found, expected, "{name}");
    }
}
