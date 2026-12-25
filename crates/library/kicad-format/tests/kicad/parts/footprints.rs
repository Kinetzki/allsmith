use allsmith_electronics_model::{
    Angle, ComponentModel, Footprint, Forbidden, Horizontal, Keepout, Layer, LayerDrawing, LayerSet, LayerText, Length,
    Mount, Pad, PadKind, PadRules, PadShape, Point, Presence, Ratio, Shape, Side, Size, TextPlace, TextStyle,
};
use allsmith_kicad_format::read_footprint;

use crate::parts::support::{PLUG, footprint, source};

fn um(um: i64) -> Length {
    Length::from_um(um)
}

#[test]
fn a_footprint_has_everything_that_its_file_says() {
    let reading = read_footprint(source(PLUG)).unwrap();
    let layers = LayerSet::from_names(["*.Cu", "*.Mask"]).unwrap();
    let pad = |number: &str, x: i64, angle: i32, shape: PadShape, hole: Size, offset: Point| Pad {
        number: number.to_owned(),
        kind: PadKind::Through,
        at: Point::um(x, -500),
        angle: Angle::from_degrees(angle),
        shape,
        offset,
        hole: Some(hole),
        layers,
        rules: PadRules::default(),
    };
    let text = |layer: Layer, text: &str, at: Point, angle: i32, style: TextStyle, hidden: bool| LayerText {
        layer,
        text: text.to_owned(),
        place: TextPlace { at, angle: Angle::from_degrees(angle), style, hidden },
    };
    let body = Layer::Body(Side::Front);
    let print = Layer::Print(Side::Front);
    let small = TextStyle { size: Size::new(um(600), um(800)), italic: true, ..TextStyle::plain(um(800), um(120)) };
    let left = TextStyle { horizontal: Horizontal::Left, ..TextStyle::BOARD };
    let expected = Footprint {
        id: reading.item.part.id,
        name: "Plug".to_owned(),
        source: None,
        description: "Plug with a slot".to_owned(),
        mount: Mount::ThroughHole,
        presence: Presence::default(),
        height: None,
        models: vec![ComponentModel {
            file: "Plugs.3dshapes/Plug.step".to_owned(),
            copy: None,
            offset: [um(1000), um(-2000), um(500)],
            rotation: [270, 0, 45].map(Angle::from_degrees),
            scale: [Ratio::ONE; 3],
        }],
        reference_text: text(print, "${REFERENCE}", Point::um(0, 3000), 0, TextStyle::BOARD, false),
        value_text: text(body, "${VALUE}", Point::um(0, -3000), 0, left, true),
        pads: vec![
            pad(
                "1",
                -1500,
                0,
                PadShape::Rectangle { size: Size::new(um(1800), um(1600)) },
                Size::square(um(1000)),
                Point::ORIGIN,
            ),
            pad(
                "2",
                1500,
                30,
                PadShape::Oval { size: Size::new(um(1600), um(2400)) },
                Size::new(um(800), um(1600)),
                Point::um(100, 200),
            ),
        ],
        drawings: vec![LayerDrawing {
            layer: print,
            shape: Shape::Lines { points: vec![Point::um(-2000, 1000), Point::um(2000, 1000)] },
            width: um(120),
            filled: false,
        }],
        texts: vec![text(body, "${REFERENCE}", Point::um(0, -1000), 90, small, false)],
        keepouts: vec![Keepout {
            layers: LayerSet::from_names(["F.Cu", "B.Cu"]).unwrap(),
            outline: vec![Point::um(-1000, 2000), Point::um(1000, 2000), Point::um(0, 1000)],
            forbids: Forbidden { tracks: true, vias: true, areas: true, ..Forbidden::default() },
        }],
        net_ties: Vec::new(),
    };
    assert_eq!(reading.item.part, expected);
    assert_eq!(reading.item.keywords, "plug power");
    assert_eq!(reading.left_out, []);
}

/// In a board, pads and texts say how they are turned on the board, not in the footprint.
#[test]
fn a_footprint_that_is_turned_is_read_as_if_it_were_not() {
    let part = footprint(
        r#"(at 10 20 90)
            (pad "1" smd rect (at 1 0 120) (size 1 1) (layers "F.Cu"))
            (fp_text user "x" (at 0 0 90) (layer "F.Fab") (effects (font (size 1 1))))"#,
    )
    .item
    .part;
    assert_eq!((part.pads[0].at, part.pads[0].angle), (Point::um(1000, 0), Angle::from_degrees(30)));
    assert_eq!(part.texts[0].place.angle, Angle::ZERO);
}

#[test]
fn an_area_that_forbids_nothing_is_no_keep_out() {
    let marks = "(tracks allowed) (vias allowed) (pads allowed) (copperpour allowed) (footprints allowed)";
    let outline = "(polygon (pts (xy 0 0) (xy 1 0) (xy 1 1)))";
    let reading = footprint(&format!("(zone (layer \"F.Cu\") (keepout {marks}) {outline})"));
    assert_eq!(reading.item.part.keepouts, []);
    assert_eq!(reading.left_out, []);
}
