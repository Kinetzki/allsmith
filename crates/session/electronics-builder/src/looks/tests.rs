//! The exact texts, because their checksums are in project files.

use std::sync::Arc;

use allsmith_electronics_model::{
    Angle, AreaFill, AreaId, Board, ComponentSimulation, CopperLayer, Side, SimulationModelId, TextStyle,
    testing::{Sample, every_board_item, every_circuit_item, track, via},
};
use allsmith_electronics_state::{FootprintOwner, Netlist, Outline};

use super::*;

fn board_state(board: Board, footprints: Vec<Arc<PlacedFootprint>>) -> BoardState {
    BoardState {
        board: Arc::new(board),
        outline: Outline::Missing { reason: String::new() },
        footprints,
        open_connections: Vec::new(),
        areas: Vec::new(),
        bare_vias: Default::default(),
        problems: Vec::new(),
        is_settled: true,
    }
}

#[test]
fn copper_is_known_by_its_place_size_and_net() {
    let track = &track("GND", CopperLayer::BACK, &[Point::nm(1, -2), Point::um(3, 4)])[0];
    assert_eq!(of_track(track), "B.Cu 200000 1,-2 3000,4000 GND");
    assert_eq!(of_via(&via("GND", Point::nm(1, -2))), "1,-2 600000 300000 F.Cu B.Cu GND");
    let without_net = Via { net: None, ..Via::clone(&via("GND", Point::ORIGIN)) };
    assert_eq!(of_via(&without_net), "0,0 600000 300000 F.Cu B.Cu ");
    let with_fewer_rings = Via { rings: ViaRings::JoinedAndEnds, ..Via::clone(&via("GND", Point::ORIGIN)) };
    assert_eq!(of_via(&with_fewer_rings), "0,0 600000 300000 F.Cu B.Cu GND joined and ends");
}

#[test]
fn an_area_is_known_by_its_outline_and_how_it_is_filled() {
    let corners = |size: i64| vec![Point::ORIGIN, Point::nm(size, 0), Point::nm(0, size)];
    let copper = AreaKind::Copper { net: Some("GND".into()), priority: 3, fill: AreaFill::default() };
    let area = Area {
        id: AreaId::new(),
        name: "It does not matter".into(),
        layers: LayerSet::from_names(["F&B.Cu"]).unwrap(),
        outline: corners(9),
        cutouts: vec![corners(2), corners(1)],
        kind: copper,
    };
    let outlines = "F.Cu,B.Cu 0,0;9,0;0,9 0,0;2,0;0,2|0,0;1,0;0,1";
    let fill = "copper GND 3 [500000, 250000, 500000, 500000] Spokes Remove";
    assert_eq!(of_area(&area), format!("{outlines} {fill}"));
    let forbids = Forbidden { vias: true, ..Forbidden::default() };
    let keepout = Area { kind: AreaKind::Keepout { forbids }, ..area };
    assert_eq!(of_area(&keepout), format!("{outlines} keepout [false, true, false, false, false]"));
}

#[test]
fn a_text_is_known_by_its_words_and_place() {
    let style = TextStyle::BOARD;
    let place = TextPlace { at: Point::nm(5, 6), angle: Angle::from_degrees(90), style, hidden: false };
    let text = LayerText { layer: Layer::Print(Side::Back), text: "Hello".into(), place };
    assert_eq!(of_text(&text), "B.SilkS 5,6 90 false [1000000, 1000000, 150000] false Center Center Hello");
}

#[test]
fn a_component_is_known_by_its_place_pads_and_courtyard() {
    let sample = Sample::new().with("R", &["R1"]);
    let mut placed = PlacedFootprint {
        owner: FootprintOwner::Component(sample.id_of("R1")),
        reference: "R1".into(),
        value: String::new(),
        footprint: Arc::clone(sample.footprint("Pins_1x02")),
        at: Point::um(10, 20),
        angle: Angle::ZERO,
        side: Side::Front,
        is_placed: true,
        is_locked: false,
        is_fitted: true,
        presence: Default::default(),
        reference_place: None,
        value_place: None,
        nets: vec![Some("GND".into()), None],
        copper_layers: 2,
    };
    let look = of_footprint(&placed);
    let [place, first, second, courtyard] = look.split('/').collect::<Vec<_>>()[..] else { panic!("{look}") };
    assert_eq!(place, "true 10000,20000 0 Front");
    assert!(first.ends_with(" 500000:0,1270000"), "{first}");
    assert!(second.ends_with(" 850000:0,-1270000 500000:0,-1270000"), "{second}");
    assert!(courtyard.starts_with("F.CrtYd 25000:"), "{courtyard}");

    let pad = of_pad(&placed.pad(1).unwrap());
    assert!(pad.ends_with(" 850000:10000,-1250000 500000:10000,-1250000 "), "{pad}");
    assert!(of_pad(&placed.pad(0).unwrap()).ends_with(" GND"));
    placed.at = Point::um(10, 21);
    assert_ne!(of_pad(&placed.pad(1).unwrap()), pad);
    assert_ne!(of_footprint(&placed), look);
}

#[test]
fn every_item_has_a_look_of_its_own() {
    let sample = every_circuit_item();
    let board = every_board_item(&sample);
    let ids = |board: &Board| -> HashSet<BoardItem> {
        let tracks = board.tracks.iter().map(|track| BoardItem::Track(track.id));
        let vias = board.vias.iter().map(|via| BoardItem::Via(via.id));
        let areas = board.areas.iter().map(|area| BoardItem::Area(area.id));
        let texts = board.texts.iter().map(|text| BoardItem::Text(text.id));
        let drawings = board.drawings.iter().map(|drawing| BoardItem::Drawing(drawing.id));
        tracks.chain(vias).chain(areas).chain(texts).chain(drawings).collect()
    };
    let wanted = ids(&board);
    let looks = on_board(&board_state(board, Vec::new()), &wanted);
    assert_eq!(looks.len(), wanted.len());
    assert_eq!(looks.values().collect::<HashSet<_>>().len(), wanted.len());
    let gone = on_board(&board_state(sample.board(), Vec::new()), &wanted);
    assert!(gone.is_empty());
}

fn circuit_state(sample: &Sample) -> CircuitState {
    CircuitState {
        circuit: Arc::new(sample.circuit.clone()),
        symbols: sample.symbols.iter().map(|symbol| (symbol.id, Arc::clone(symbol))).collect(),
        footprints: None,
        simulation_models: Default::default(),
        netlist: Netlist::default(),
        problems: Vec::new(),
    }
}

#[test]
fn items_on_pages_are_known_by_their_place_and_net() {
    let sample = Sample::new().with("R", &["R1"]).connect("GND", &[("R1", "2")]);
    let component = &sample.circuit.components[0];
    let place = &component.units[0];
    let state = circuit_state(&sample);
    let unit = PageItem::Unit { component: component.id, unit: 1 };
    let pin = PageItem::Pin { component: component.id, number: "2".into() };
    let looks = on_pages(&state, &[unit.clone(), pin.clone()].into());
    let on_page = format!("{} 25400000,101600000 None false", place.page);
    assert_eq!(looks[&unit], format!("{} {on_page}", component.symbol));
    assert_eq!(looks[&pin], format!("{on_page} 0,-3810000 Passive "));
    assert_eq!(looks.len(), 2);
}

#[test]
fn t_erc_07_a_unit_tells_of_a_model_that_was_chosen_for_another_value() {
    let mut sample = Sample::new().with("R", &["R1"]);
    let unit = PageItem::Unit { component: sample.id_of("R1"), unit: 1 };
    let look = |sample: &Sample| on_pages(&circuit_state(sample), &[unit.clone()].into()).remove(&unit).unwrap();
    let without = look(&sample);
    let model = SimulationModelId::new();
    let mut with_model = |for_value: Option<&str>| {
        let component = Arc::make_mut(&mut sample.circuit.components[0]);
        component.value = "SS34".into();
        let for_value = for_value.map(str::to_owned);
        component.simulation = Some(ComponentSimulation::Model { model, copies: Vec::new(), for_value });
        look(&sample)
    };
    assert_eq!(with_model(None), without);
    assert_eq!(with_model(Some("1N4148")), format!("{without} {model} 1N4148|SS34"));
}
