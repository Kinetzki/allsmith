//! Boards to be drawn.

use std::sync::Arc;

use allsmith_electronics_model::*;
use allsmith_electronics_state::{BoardItem, BoardState, FilledArea, FootprintOwner, Outline, PlacedFootprint};
use allsmith_flat_view::BoardView;

use super::mm;

pub fn layers(names: &[&str]) -> LayerSet {
    LayerSet::from_names(names.iter().copied()).unwrap()
}

pub fn showing(names: &[&str]) -> BoardView {
    BoardView { layers: layers(names), top: None, open_connections: true }
}

pub fn everything() -> BoardView {
    let all = ["*.Cu", "*.Adhes", "*.Paste", "*.SilkS", "*.Mask", "*.CrtYd", "*.Fab", "Edge.Cuts", "Margin"];
    let further = ["Dwgs.User", "Cmts.User", "Eco1.User", "Eco2.User"];
    let own = (1..=45).map(Layer::User).collect();
    BoardView { layers: layers(&all).and(layers(&further)).and(own), top: None, open_connections: true }
}

pub fn lay(footprint: Footprint, at: Point) -> PlacedFootprint {
    PlacedFootprint {
        owner: FootprintOwner::Component(ComponentId::new()),
        reference: "R1".into(),
        value: "10k".into(),
        nets: vec![None; footprint.pads.len()],
        footprint: Arc::new(footprint),
        at,
        angle: Angle::ZERO,
        side: Side::Front,
        is_placed: true,
        is_locked: false,
        is_fitted: true,
        presence: Presence::default(),
        reference_place: None,
        value_place: None,
        copper_layers: 4,
    }
}

/// A board with four copper layers and nothing on it.
pub fn empty_state() -> BoardState {
    let mut board = Board::new(BoardId::new(), "Main", None);
    board.copper_layers = 4;
    let outline = Outline::Missing { reason: "nobody has drawn one".into() };
    BoardState {
        board: Arc::new(board),
        outline,
        footprints: Vec::new(),
        open_connections: Vec::new(),
        areas: Vec::new(),
        bare_vias: Default::default(),
        problems: Vec::new(),
        is_settled: true,
    }
}

/// The corners of an upright one, counterclockwise.
pub fn rectangle([left, bottom]: [f64; 2], [right, top]: [f64; 2]) -> Vec<Point> {
    vec![mm(left, bottom), mm(right, bottom), mm(right, top), mm(left, top)]
}

pub fn copper_area(names: &[&str], outline: Vec<Point>) -> Area {
    let kind = AreaKind::Copper { net: None, priority: 0, fill: AreaFill::default() };
    Area { id: AreaId::new(), name: String::new(), layers: layers(names), outline, cutouts: Vec::new(), kind }
}

pub fn keepout_area(names: &[&str], outline: Vec<Point>) -> Area {
    let forbids = Forbidden { tracks: true, ..Forbidden::default() };
    Area { kind: AreaKind::Keepout { forbids }, ..copper_area(names, outline) }
}

pub fn filled(area: &Area, layer: CopperLayer, pieces: Vec<Region>) -> FilledArea {
    FilledArea { area: area.id, layer, net: None, pieces, islands: Vec::new(), mark: 0 }
}

pub fn with_areas(areas: impl IntoIterator<Item = Area>, filled: impl IntoIterator<Item = FilledArea>) -> BoardState {
    let mut state = empty_state();
    Arc::make_mut(&mut state.board).areas = areas.into_iter().map(Arc::new).collect();
    BoardState { areas: filled.into_iter().map(Arc::new).collect(), ..state }
}

pub fn with_footprints(footprints: impl IntoIterator<Item = PlacedFootprint>) -> BoardState {
    BoardState { footprints: footprints.into_iter().map(Arc::new).collect(), ..empty_state() }
}

/// One pad at (10, 10), 2 mm wide and 1 mm high.
pub fn with_pad(change: impl FnOnce(&mut Pad)) -> BoardState {
    let mut footprint = testing::chip("Pad");
    let mut pad = footprint.pads.remove(0);
    pad.at = Point::ORIGIN;
    pad.shape = PadShape::Rectangle { size: Size::new(Length::from_um(2000), Length::from_um(1000)) };
    change(&mut pad);
    footprint.pads = vec![pad];
    footprint.drawings.clear();
    with_footprints([lay(footprint, mm(10.0, 10.0))])
}

pub fn pad_item(state: &BoardState) -> String {
    BoardItem::Pad { owner: state.footprints[0].owner, index: 0 }.to_string()
}
