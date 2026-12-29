//! Boards that have much on them.

use std::sync::Arc;

use allsmith_electronics_model::{
    Angle, Area, AreaFill, AreaId, AreaJoin, AreaKind, Board, BoardDrawing, BoardText, CopperLayer, CopperThickness,
    Islands, Layer, LayerDrawing, LayerSet, LayerText, MarkId, NamedClass, NetClass, Ratio, Side, TextPlace, TextStyle,
    testing::{Sample, every_board_item, every_circuit_item, track, via},
};
use allsmith_electronics_state::BoardState;

use super::{
    everything::{HOSTILE, every_kind_of_thing, every_shape, length, mm},
    support::{settled, settled_with},
};

pub fn small_circuit() -> Sample {
    Sample::new()
        .with("R", &["R1", "R2"])
        .with("C", &["C1"])
        .with("MCU", &["U1"])
        .connect("GND", &[("R1", "1"), ("C1", "2"), ("U1", "2")])
        .connect("Net/with/slashes", &[("R1", "2"), ("R2", "1")])
}

pub fn small() -> Arc<BoardState> {
    let sample = small_circuit();
    settled(&sample, sample.board())
}

pub fn every_item() -> Arc<BoardState> {
    let sample = every_circuit_item();
    let mut board = every_board_item(&sample);
    // KiCad puts what touches on the same net, so the via must not end a track of another one.
    board.vias = vec![via("SDA", mm(3.0, 5.0))];
    settled(&sample, board)
}

/// The footprint that has everything, once for each angle and side.
pub fn turned(copper_layers: u8) -> Arc<BoardState> {
    let angles = [0.0, 45.0, 90.0, 90.000_001, 123.456_789, 180.0, 269.999_999, 270.0, 359.999_999];
    let references: Vec<String> = (1..=2 * angles.len()).map(|number| format!("R{number}")).collect();
    let mut sample = Sample::new().with("R", &references.iter().map(String::as_str).collect::<Vec<_>>());
    let mut footprint = every_kind_of_thing();
    // KiCad makes fields of its own out of hidden ones.
    footprint.texts.retain(|text| !text.place.hidden);
    let footprint = Arc::new(footprint);
    for component in &mut sample.circuit.components {
        Arc::make_mut(component).footprint = Some(footprint.id);
    }
    let mut board = sample.board();
    board.copper_layers = copper_layers;
    board.copper_thickness = CopperThickness { outer: length(0.07), inner: length(0.035) };
    for (index, placement) in board.placements.iter_mut().enumerate() {
        let placement = Arc::make_mut(placement);
        placement.angle = Angle::try_from(angles[index / 2]).unwrap();
        placement.side = [Side::Front, Side::Back][index % 2];
        placement.at = mm(50.0 * index as f64 + 0.000_001, -20.0);
        let place =
            TextPlace { at: mm(1.0, 2.5), angle: Angle::from_degrees(70), style: TextStyle::BOARD, hidden: false };
        placement.reference_text = (index % 3 == 0).then_some(place);
        placement.value_text = (index % 4 == 0).then_some(TextPlace { hidden: true, ..place });
    }
    settled_with(&sample, vec![footprint], board)
}

fn every_layer() -> Vec<Layer> {
    let sided = [Layer::Adhesive, Layer::Paste, Layer::Print, Layer::Mask, Layer::Courtyard, Layer::Body];
    let both = |layer: fn(Side) -> Layer| [layer(Side::Front), layer(Side::Back)];
    let single = [Layer::Margin, Layer::Drawings, Layer::Comments, Layer::Eco(1), Layer::Eco(2)];
    let copper = CopperLayer::stack(CopperLayer::MAX_COUNT).map(Layer::Copper);
    copper.chain(sided.into_iter().flat_map(both)).chain(single).chain((1..=45).map(Layer::User)).collect()
}

/// Every shape and a text on every layer, and vias between all neighbours of 32 layers.
pub fn every_layer_used() -> Arc<BoardState> {
    let sample = small_circuit();
    let mut board = Board { copper_layers: CopperLayer::MAX_COUNT, ..sample.board() };
    for (row, layer) in every_layer().into_iter().enumerate() {
        let net = matches!(layer, Layer::Copper(_)).then(|| "GND".into());
        for (column, shape) in every_shape().into_iter().enumerate() {
            let width = length(0.1 + 0.001 * row as f64);
            let drawing = LayerDrawing { layer, shape, width, filled: column % 2 == 0 };
            board.drawings.push(Arc::new(BoardDrawing { id: MarkId::new(), drawing, net: net.clone() }));
        }
        let angle = Angle::try_from(5.3 * row as f64).unwrap();
        let place = TextPlace { at: mm(row as f64, 0.0), angle, style: TextStyle::BOARD, hidden: false };
        let text = LayerText { layer, text: format!("{HOSTILE} {row}"), place };
        board.texts.push(Arc::new(BoardText { id: MarkId::new(), text }));
    }
    let layers: Vec<CopperLayer> = CopperLayer::stack(CopperLayer::MAX_COUNT).collect();
    for (index, pair) in layers.windows(2).enumerate() {
        // Away from all else, because KiCad puts what touches on the same net.
        let at = mm(2.0 * index as f64, -40.0);
        let mut joined = (*via("Net/with/slashes", at)).clone();
        (joined.from, joined.to) = (pair[0], pair[1]);
        let mut tracks = track("Net/with/slashes", pair[0], &[at, mm(2.0 * index as f64 + 0.123_457, -47.000_001)]);
        if index % 3 == 0 {
            joined.net = None;
            tracks.iter_mut().for_each(|track| Arc::make_mut(track).net = None);
        }
        board.vias.push(Arc::new(joined));
        board.tracks.extend(tracks);
    }
    settled(&sample, board)
}

/// Areas of every kind, net classes, and nothing left as KiCad has it for a new board.
pub fn own_rules() -> Arc<BoardState> {
    let sample = small_circuit();
    let mut board = sample.board();
    let joins = [AreaJoin::Spokes, AreaJoin::Solid, AreaJoin::SpokesForHoles, AreaJoin::None];
    for (index, pads) in joins.into_iter().enumerate() {
        let fill = AreaFill {
            clearance: length(0.2 + 0.1 * index as f64),
            min_width: length(0.200_001),
            pads,
            spoke_gap: length(0.3),
            spoke_width: length(0.35),
            islands: [Islands::Remove, Islands::Keep][index % 2],
        };
        let left = 10.0 * index as f64;
        board.areas.push(Arc::new(Area {
            id: AreaId::new(),
            name: ["", HOSTILE][index % 2].into(),
            layers: LayerSet::from_names([["F.Cu", "*.Cu"][index % 2]]).unwrap(),
            outline: vec![mm(left, 2.0), mm(left + 9.0, 2.0), mm(left + 9.0, 20.0), mm(left, 20.5)],
            cutouts: vec![vec![mm(left + 3.0, 3.0), mm(left + 4.0, 3.0), mm(left + 4.0, 4.0)]],
            kind: AreaKind::Copper { net: (index != 2).then(|| "GND".into()), priority: 3 * index as u32, fill },
        }));
    }
    let class = |clearance: f64| NetClass { clearance: length(clearance), ..NetClass::default() };
    board.rules.default = class(0.175);
    board.rules.minimum.clearance = length(0.111_111);
    board.rules.minimum.spokes = 1;
    let named = |name: &str, clearance: f64, nets: &[&str]| NamedClass {
        name: name.into(),
        class: class(clearance),
        nets: nets.iter().map(|net| (*net).into()).collect(),
    };
    board.rules.classes = vec![
        named("Supply", 0.3, &["GND", "is on nothing"]),
        named(HOSTILE, 0.4, &["Net/with/slashes"]),
        named("a", 0.5, &[]),
    ];
    board.openings.mask_margin = length(0.05);
    board.openings.paste_margin = length(-0.02);
    board.openings.paste_ratio = Ratio::try_from(-0.1).unwrap();
    board.openings.covers_vias = [true, false];
    board.thickness = length(0.8);
    board.copper_thickness.outer = length(0.105);
    settled(&sample, board)
}
