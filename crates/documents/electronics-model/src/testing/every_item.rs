use std::sync::Arc;

use super::{Sample, track, via};
use crate::*;

const HOSTILE: &str = "<b>\"'; DROP \\ 東京 \u{202e} ~{x}";

fn words() -> TextPlace {
    let style = TextStyle {
        italic: true,
        horizontal: Horizontal::Right,
        vertical: Vertical::Bottom,
        ..TextStyle::plain(Length::from_nm(1_234_567), Length::from_nm(1))
    };
    TextPlace { at: Point::nm(-1, 999_999_999), angle: Angle::from_degrees(-45), style, hidden: true }
}

fn accepted(items: &[&str]) -> Arc<AcceptedProblem> {
    let items = items.iter().map(|item| item.to_string()).collect();
    let looks = "0123456789abcdef".into();
    Arc::new(AcceptedProblem { rule: "clearance".into(), items, looks, note: HOSTILE.into() })
}

/// Two pages with every kind of item on them.
pub fn every_circuit_item() -> Sample {
    let mut sample = Sample::new().with("R", &["R1", "r_2"]).with("MCU", &["U1"]);
    sample = sample.connect(HOSTILE, &[("R1", "1"), ("U1", "3")]);
    let gnd = sample.symbol("GND").id;
    let component = Arc::make_mut(&mut sample.circuit.components[1]);
    component.value = HOSTILE.into();
    component.pins.insert("2".into(), PinUse::Unused);
    component.fields.insert("Manufacturer".into(), HOSTILE.into());
    component.fitted = false;
    component.presence.in_bill = false;
    component.footprint = None;
    component.units[0].turn = Turn::ThreeQuarters;
    component.units[0].mirrored = true;
    component.units[0].value_text = Some(words());

    let mut page = Page::new(PageId::new(), HOSTILE);
    page.wires.push(Arc::new(Wire { id: WireId::new(), from: Point::ORIGIN, to: Point::um(2540, 0) }));
    page.labels.push(Arc::new(Label { id: LabelId::new(), net: "SDA".into(), at: Point::ORIGIN, turn: Turn::Half }));
    page.supplies.push(Arc::new(Supply {
        id: SupplyId::new(),
        symbol: gnd,
        net: "GND".into(),
        at: Point::um(2540, 0),
        turn: Turn::Quarter,
        mirrored: true,
    }));
    page.texts.push(Arc::new(PageText { id: MarkId::new(), text: HOSTILE.into(), place: words() }));
    sample.circuit.pages.push(Arc::new(page));
    sample.circuit.accepted = vec![accepted(&["pin:1:2", "pin:1:A~{B}"])];
    sample
}

/// The board of that circuit with every kind of item on it.
pub fn every_board_item(sample: &Sample) -> Board {
    let mut board = sample.board();
    let corner = |x: i64, y: i64| Point::um(x * 1000, y * 1000);
    let square = |from: i64, to: i64| vec![corner(from, from), corner(to, from), corner(to, to), corner(from, to)];
    let shapes = vec![
        Shape::Polygon { points: square(0, 60) },
        Shape::Circle { center: corner(5, 5), radius: Length::from_um(1600) },
        Shape::Lines { points: vec![corner(10, 10), corner(20, 10)] },
        Shape::Arc { start: corner(20, 10), middle: corner(21, 11), end: corner(20, 12) },
        Shape::Curve { points: [corner(20, 12), corner(15, 14), corner(12, 14), corner(10, 10)] },
    ];
    board.outline = BoardOutline::Own { shapes: shapes.clone() };
    board.copper_layers = 4;
    let nets = vec![HOSTILE.into(), "SDA".into()];
    board.rules.classes.push(NamedClass { name: "Supply".into(), class: NetClass::default(), nets });
    board.openings.paste_ratio = Ratio::try_from(-0.05).expect("this is a factor");
    let placement = Arc::make_mut(&mut board.placements[1]);
    placement.side = Side::Back;
    placement.angle = Angle::try_from(33.333_333).expect("this is an angle");
    placement.locked = true;
    placement.reference_text = Some(words());
    board.placements.remove(2);
    board.loose.push(Arc::new(LooseFootprint {
        id: LooseId::new(),
        reference: String::new(),
        value: HOSTILE.into(),
        footprint: sample.footprint("Pins_1x02").id,
        at: corner(30, 30),
        angle: Angle::from_degrees(90),
        side: Side::Back,
        locked: true,
        fitted: false,
        presence: Presence { on_board: true, in_bill: false, in_placement: false },
        pads: [("1".into(), "SDA".into())].into(),
        reference_text: None,
        value_text: Some(words()),
    }));
    board.tracks = track(HOSTILE, CopperLayer::BACK, &[corner(1, 1), corner(2, 1), corner(3, 2)]);
    board.vias = vec![via("SDA", corner(3, 2))];
    let copper = AreaKind::Copper { net: Some("SDA".into()), priority: 3, fill: AreaFill::default() };
    let forbids = Forbidden { tracks: true, components: true, ..Forbidden::default() };
    for (kind, layers) in [(copper, "F&B.Cu"), (AreaKind::Keepout { forbids }, "*.Cu")] {
        board.areas.push(Arc::new(Area {
            id: AreaId::new(),
            name: HOSTILE.into(),
            layers: LayerSet::from_names([layers]).expect("these are layers"),
            outline: square(30, 50),
            cutouts: vec![square(35, 36), square(40, 41)],
            kind,
        }));
    }
    let text = LayerText { layer: Layer::Copper(CopperLayer::FRONT), text: HOSTILE.into(), place: words() };
    board.texts.push(Arc::new(BoardText { id: MarkId::new(), text }));
    for shape in shapes {
        let drawing = LayerDrawing { layer: Layer::User(45), shape, width: Length::from_nm(1), filled: true };
        board.drawings.push(Arc::new(BoardDrawing { id: MarkId::new(), drawing, net: Some("SDA".into()) }));
    }
    board.accepted = vec![accepted(&["track:1", "via:2"]), accepted(&[])];
    board
}
