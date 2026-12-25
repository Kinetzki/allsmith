use std::sync::Arc;

use allsmith_electronics_model::{
    testing::{every_board_item, every_circuit_item, via},
    *,
};
use allsmith_electronics_state::{BoardItem, BoardState, PlacedFootprint};
use allsmith_flat_scene::{FlatScene, Piece};
use allsmith_flat_view::{BoardView, board};

use crate::support::{
    area, assert_near,
    boards::{empty_state, everything, lay, pad_item, showing, with_footprints, with_pad},
    items, mm, names, piece, strokes,
};

/// The layers of a scene from the bottom to the top.
fn order(scene: &FlatScene) -> Vec<&str> {
    let mut order: Vec<&str> = scene.pieces.iter().map(|piece| piece.name.split('/').next().unwrap()).collect();
    order.dedup();
    order
}

#[test]
fn layers_lie_on_each_other_as_in_kicad() {
    let mut state = empty_state();
    let board_model = Arc::make_mut(&mut state.board);
    board_model.copper_layers = 32;
    board_model.vias = vec![via("SDA", mm(10.0, 5.0))];
    let shape = Shape::Lines { points: vec![mm(0.0, 0.0), mm(5.0, 0.0)] };
    let drawings = everything().layers.iter().map(|layer| {
        let drawing = LayerDrawing { layer, shape: shape.clone(), width: Length::from_um(100), filled: false };
        Arc::new(BoardDrawing { id: MarkId::new(), drawing, net: None })
    });
    board_model.drawings = drawings.collect();

    let sided =
        |side: &str| ["Fab", "CrtYd", "Adhes", "Paste", "SilkS", "Mask", "Cu"].map(|kind| format!("{side}.{kind}"));
    let inner = (1..=30).rev().map(|number| format!("In{number}.Cu"));
    let own = (1..=45).rev().map(|number| format!("User.{number}"));
    let further = ["Margin", "Edge.Cuts", "Eco2.User", "Eco1.User", "Cmts.User", "Dwgs.User"].map(str::to_owned);
    let usual: Vec<String> = sided("B")
        .into_iter()
        .chain(inner)
        .chain(sided("F"))
        .chain(["holes".into()])
        .chain(own)
        .chain(further)
        .collect();

    let cases = [
        ("F.Cu", "F.Fab F.CrtYd F.Adhes F.Paste F.SilkS F.Mask F.Cu holes"),
        ("B.Cu", "B.Fab B.CrtYd B.Adhes B.Paste B.SilkS B.Mask B.Cu holes"),
        ("In2.Cu", "In2.Cu holes"),
        ("F.SilkS", "F.Fab F.CrtYd F.Adhes F.Paste F.Mask F.Cu holes F.SilkS"),
        ("B.Mask", "B.Fab B.CrtYd B.Adhes B.Paste B.SilkS B.Cu holes B.Mask"),
        ("Dwgs.User", "holes Dwgs.User"),
        ("User.7", "holes User.7"),
    ];
    assert_eq!(order(&board(&state, &everything())), usual);
    for (top, raised) in cases {
        let raised: Vec<&str> = raised.split(' ').collect();
        let below = usual.iter().map(String::as_str).filter(|layer| !raised.contains(layer));
        let expected: Vec<&str> = below.chain(raised.iter().copied()).collect();
        let view = BoardView { top: Some(top.parse().unwrap()), ..everything() };
        assert_eq!(order(&board(&state, &view)), expected, "{top}");
    }
}

#[test]
fn a_layer_that_the_board_lacks_is_not_drawn() {
    let mut state = with_footprints([lay(testing::header("Pins_1x02"), mm(10.0, 10.0))]);
    Arc::make_mut(&mut state.board).copper_layers = 2;
    assert_eq!(order(&board(&state, &showing(&["*.Cu"]))), ["B.Cu", "F.Cu", "holes"]);
    assert_eq!(names(&board(&state, &showing(&["In1.Cu"]))), [""; 0]);
}

#[test]
fn hiding_a_layer_drops_only_its_own_pieces() {
    let sample = every_circuit_item();
    let footprints = ["R_0603", "Pins_1x02"].map(|name| lay(Footprint::clone(sample.footprint(name)), mm(20.0, 20.0)));
    let state = BoardState { board: Arc::new(every_board_item(&sample)), ..with_footprints(footprints) };
    let all = board(&state, &everything()).pieces;
    for hidden in everything().layers.iter() {
        let layers = everything().layers.iter().filter(|layer| *layer != hidden).collect();
        let left = board(&state, &BoardView { layers, ..everything() }).pieces;
        let its_own = format!("{hidden}/");
        let expected: Vec<_> = all.iter().filter(|piece| !piece.name.starts_with(&its_own)).cloned().collect();
        assert_eq!(left, expected, "{hidden}");
    }
}

#[test]
fn everything_on_a_translucent_layer_forms_one_piece() {
    let mut state = with_pad(|_| {});
    let place = TextPlace { at: mm(10.0, 10.0), angle: Angle::ZERO, style: TextStyle::BOARD, hidden: false };
    let text = LayerText { layer: Layer::Mask(Side::Front), text: "MASK".into(), place };
    let text = BoardText { id: MarkId::new(), text };
    let item = BoardItem::Text(text.id).to_string();
    Arc::make_mut(&mut state.board).texts = vec![Arc::new(text)];
    let scene = board(&state, &showing(&["F.Mask"]));
    assert_eq!(names(&scene), ["F.Mask/openings"]);
    let openings = &scene.pieces[0];
    assert_eq!(openings.color, [216, 100, 255, 102]);
    let of_pad = openings
        .triangle_items
        .iter()
        .zip(&openings.triangles)
        .filter(|([index], _)| openings.item(*index) == Some(&pad_item(&state)));
    let of_pad = Piece { triangles: of_pad.map(|(_, triangle)| *triangle).collect(), ..Piece::clone(openings) };
    assert!((area(&of_pad) - 2.0).abs() < 1e-3, "the pad lies on the text and is whole");
    assert!(area(openings) > 2.3, "what the pad does not cover of the text is there: {}", area(openings));
    assert!(items(openings).contains(&item.as_str()));
}

#[test]
fn lines_without_a_width_are_as_thin_as_the_screen_allows() {
    let shape = Shape::Lines { points: vec![mm(0.0, 0.0), mm(5.0, 0.0)] };
    let drawing = LayerDrawing { layer: Layer::Body(Side::Front), shape, width: Length::ZERO, filled: false };
    let mut footprint = testing::chip("R_0603");
    footprint.drawings = vec![drawing.clone()];
    let mut state = with_footprints([lay(footprint, mm(10.0, 10.0))]);
    let own = BoardDrawing { id: MarkId::new(), drawing, net: None };
    Arc::make_mut(&mut state.board).drawings = vec![Arc::new(own.clone())];
    let scene = board(&state, &showing(&["F.Fab"]));
    let drawings = piece(&scene, "F.Fab/drawings");
    assert_near(&strokes(drawings, &BoardItem::Drawing(own.id).to_string()), &[[0.0, 0.0, 5.0, 0.0, 0.0]]);
    let of_footprint = BoardItem::Footprint(state.footprints[0].owner).to_string();
    assert_near(&strokes(drawings, &of_footprint), &[[10.0, 10.0, 15.0, 10.0, 0.0]]);
}

#[test]
fn a_component_that_is_not_fitted_looks_like_the_others() {
    let fitted = lay(testing::chip("R_0603"), mm(10.0, 10.0));
    let unfitted = PlacedFootprint { is_fitted: false, ..fitted.clone() };
    let [fitted, unfitted] = [fitted, unfitted].map(|footprint| board(&with_footprints([footprint]), &everything()));
    assert_eq!(fitted, unfitted);
}

#[test]
fn a_text_on_the_board_keeps_what_only_footprints_replace() {
    let mut state = empty_state();
    let place = TextPlace { at: mm(10.0, 10.0), angle: Angle::ZERO, style: TextStyle::BOARD, hidden: false };
    let shown = LayerText { layer: Layer::Comments, text: "${REFERENCE}".into(), place };
    let hidden = LayerText { place: TextPlace { hidden: true, ..place }, ..shown.clone() };
    let texts = [shown, hidden].map(|text| Arc::new(BoardText { id: MarkId::new(), text }));
    Arc::make_mut(&mut state.board).texts = texts.to_vec();
    let scene = board(&state, &everything());
    let texts = piece(&scene, "Cmts.User/texts");
    assert_eq!(texts.strokes.len(), TextStyle::BOARD.patches("${REFERENCE}").len());
}
