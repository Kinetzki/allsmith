use std::{collections::BTreeMap, sync::Arc};

use allsmith_electronics_model::{
    testing::{Sample, every_board_item, every_circuit_item, track, via},
    *,
};
use allsmith_electronics_state::{
    BoardItem, BoardState, FilledArea, FootprintOwner, OpenConnection, Outline, PlacedFootprint,
};
use allsmith_flat_scene::{Mark, View};
use allsmith_flat_view::{BoardView, board};

use crate::support::{
    area, around, assert_near,
    boards::{copper_area, empty_state, everything, filled, keepout_area, lay, rectangle, showing, with_footprints},
    items, mm, names, piece, strokes,
};

#[test]
fn t_flat_02_only_the_chosen_layers_are_drawn_in_order() {
    let sample = Sample::new();
    let (chip, header) =
        (Footprint::clone(sample.footprint("R_0603")), Footprint::clone(sample.footprint("Pins_1x02")));
    let on_front = lay(chip.clone(), mm(10.0, 15.0));
    let through = lay(header, mm(20.0, 15.0));
    let on_back = PlacedFootprint { side: Side::Back, ..lay(chip.clone(), mm(30.0, 15.0)) };
    let beside = PlacedFootprint { is_placed: false, ..lay(chip, mm(60.0, 15.0)) };
    let pads = |footprint: &PlacedFootprint| {
        [0, 1].map(|index| BoardItem::Pad { owner: footprint.owner, index }.to_string()).to_vec()
    };
    let whole = |footprint: &PlacedFootprint| vec![BoardItem::Footprint(footprint.owner).to_string()];
    let reference = |footprint: &PlacedFootprint| {
        vec![BoardItem::Caption { caption: Caption::Reference, owner: footprint.owner }.to_string()]
    };

    let inner = CopperLayer::inner(1).unwrap();
    let mut board_model = Board::clone(&empty_state().board);
    let tracks = [CopperLayer::FRONT, inner, CopperLayer::BACK]
        .map(|layer| track("SDA", layer, &[mm(5.0, 5.0), mm(10.0, 5.0)]).remove(0));
    board_model.tracks = tracks.to_vec();
    board_model.vias = vec![via("SDA", mm(10.0, 5.0))];
    let place = TextPlace { at: mm(40.0, 25.0), angle: Angle::ZERO, style: TextStyle::BOARD, hidden: false };
    let text = LayerText { layer: Layer::Print(Side::Front), text: "Rev 2".into(), place };
    board_model.texts = vec![Arc::new(BoardText { id: MarkId::new(), text })];
    let line = Shape::Lines { points: vec![mm(0.0, 0.0), mm(5.0, 0.0)] };
    let drawing = LayerDrawing { layer: Layer::Drawings, shape: line, width: Length::from_um(100), filled: false };
    board_model.drawings = vec![Arc::new(BoardDrawing { id: MarkId::new(), drawing, net: None })];
    let ground = copper_area(&["F.Cu", "In1.Cu", "B.Cu"], rectangle([1.0, 1.0], [49.0, 29.0]));
    let keepout = keepout_area(&["F.Cu", "In1.Cu"], rectangle([42.0, 2.0], [48.0, 8.0]));
    let copper = Region { outline: rectangle([2.0, 2.0], [40.0, 28.0]), holes: Vec::new() };
    let areas = [CopperLayer::FRONT, inner, CopperLayer::BACK]
        .map(|layer| Arc::new(filled(&ground, layer, vec![copper.clone()])));
    board_model.areas = [&ground, &keepout].map(|area| Arc::new(area.clone())).to_vec();
    let [ground, keepout] = [ground, keepout].map(|area| BoardItem::Area(area.id).to_string());
    let copper_on = |layer: &str| format!("{layer}/{ground}");
    let (front_copper, inner_copper, back_copper) = (copper_on("F.Cu"), copper_on("In1.Cu"), copper_on("B.Cu"));
    let (ground, keepout) = (vec![ground], vec![keepout]);
    let vias = vec![BoardItem::Via(board_model.vias[0].id).to_string()];
    let text = vec![BoardItem::Text(board_model.texts[0].id).to_string()];
    let track = |index: usize| vec![BoardItem::Track(tracks[index].id).to_string()];

    let corners = [mm(0.0, 0.0), mm(50.0, 0.0), mm(50.0, 30.0), mm(0.0, 30.0)];
    let open = OpenConnection {
        net: "SDA".into(),
        from: mm(10.0, 15.0),
        to: mm(20.0, 16.27),
        items: [BoardItem::Footprint(on_front.owner), BoardItem::Footprint(through.owner)],
    };
    let footprints = [&on_front, &through, &on_back, &beside];
    let state = BoardState {
        board: Arc::new(board_model),
        outline: Outline::Closed { edge: corners.to_vec(), cutouts: Vec::new() },
        footprints: footprints.map(|footprint| Arc::new(footprint.clone())).to_vec(),
        open_connections: vec![open],
        areas: areas.to_vec(),
        ..empty_state()
    };

    let front = |layer| BoardView { top: Some(layer), ..showing(&["F.Cu", "F.SilkS", "F.Mask", "Edge.Cuts"]) };
    let back = |layer| BoardView { top: Some(layer), ..showing(&["B.Cu", "B.SilkS", "B.Mask", "Edge.Cuts"]) };
    let none = Vec::new;
    let net = vec!["open:SDA".to_owned()];
    let holes = [
        ("holes/pad walls", pads(&through)),
        ("holes/pads", pads(&through)),
        ("holes/via walls", vias.clone()),
        ("holes/vias", vias.clone()),
    ];
    let cases = [
        (
            "front",
            front(Layer::Copper(CopperLayer::FRONT)),
            vec![
                ("Edge.Cuts/outline", none()),
                ("F.SilkS/texts", [text, reference(&on_front), reference(&through), whole(&beside)].concat()),
                ("F.Mask/openings", [pads(&on_front), pads(&through), pads(&beside)].concat()),
                (front_copper.as_str(), ground.clone()),
                ("F.Cu/area outlines", ground.clone()),
                ("F.Cu/keep-outs", keepout.clone()),
                ("F.Cu/tracks", track(0)),
                ("F.Cu/pads", [pads(&on_front), pads(&through), pads(&beside)].concat()),
                ("F.Cu/vias", vias.clone()),
            ],
        ),
        (
            "back",
            back(Layer::Copper(CopperLayer::BACK)),
            vec![
                ("Edge.Cuts/outline", none()),
                ("B.SilkS/texts", reference(&on_back)),
                ("B.Mask/openings", [pads(&through), pads(&on_back)].concat()),
                (back_copper.as_str(), ground.clone()),
                ("B.Cu/area outlines", ground.clone()),
                ("B.Cu/tracks", track(2)),
                ("B.Cu/pads", [pads(&through), pads(&on_back)].concat()),
                ("B.Cu/vias", vias.clone()),
            ],
        ),
        (
            "one inner layer",
            showing(&["In1.Cu"]),
            vec![
                (inner_copper.as_str(), ground.clone()),
                ("In1.Cu/area outlines", ground.clone()),
                ("In1.Cu/keep-outs", keepout),
                ("In1.Cu/tracks", track(1)),
                ("In1.Cu/pads", pads(&through)),
                ("In1.Cu/vias", vias),
            ],
        ),
    ];
    for (name, view, of_layers) in cases {
        let scene = board(&state, &view);
        let expected = of_layers.into_iter().chain(holes.clone()).chain([("open connections", net.clone())]);
        let drawn = scene.pieces.iter().map(|piece| (piece.name.as_str(), piece.items.clone()));
        assert_eq!(drawn.collect::<Vec<_>>(), expected.collect::<Vec<_>>(), "{name}");
        assert_near(&strokes(piece(&scene, "open connections"), &net[0]), &[[10.0, 15.0, 20.0, 16.27, 0.0]]);
    }

    let scene = board(&state, &BoardView { open_connections: false, ..showing(&["F.Cu"]) });
    assert!(!names(&scene).contains(&"open connections"));
    let first_pad = &pads(&beside)[0];
    let [left, bottom, right, top] = around(&strokes(piece(&scene, "F.Cu/pads"), first_pad));
    assert_near(&[[left, bottom, right, top]], &[[58.775, 14.525, 59.575, 15.475]]);
}

#[test]
fn t_flat_05_the_reference_and_the_value_of_a_footprint_have_names_of_their_own() {
    let chip = Footprint::clone(Sample::new().footprint("R_0603"));
    let further = LayerText { text: "+".into(), ..chip.reference_text.clone() };
    let of_component = lay(Footprint { texts: vec![further], ..chip.clone() }, mm(10.0, 15.0));
    let alone = PlacedFootprint { owner: FootprintOwner::Loose(LooseId::new()), ..lay(chip.clone(), mm(20.0, 15.0)) };
    let hidden = Some(TextPlace { hidden: true, ..chip.reference_text.place });
    let nameless = PlacedFootprint { reference_place: hidden, ..lay(chip, mm(30.0, 15.0)) };
    let caption = |caption, of: &PlacedFootprint| BoardItem::Caption { caption, owner: of.owner }.to_string();
    let whole = BoardItem::Footprint(of_component.owner).to_string();
    let references = [&of_component, &alone].map(|of| caption(Caption::Reference, of));
    let values = [&of_component, &alone, &nameless].map(|of| caption(Caption::Value, of));

    let state = with_footprints([of_component, alone, nameless]);
    let scene = board(&state, &showing(&["F.SilkS", "F.Fab"]));
    assert_eq!(items(piece(&scene, "F.SilkS/texts")), [&references[0], &whole, &references[1]]);
    assert_eq!(items(piece(&scene, "F.Fab/texts")), values);
}

#[test]
fn t_flat_03_a_new_track_changes_only_the_pieces_it_lies_in() {
    let sample = every_circuit_item();
    let mut state = with_footprints([lay(Footprint::clone(sample.footprint("Pins_1x02")), mm(30.0, 20.0))]);
    let mut board_model = every_board_item(&sample);
    board_model.tracks.extend(track("SDA", CopperLayer::FRONT, &[mm(20.0, 20.0), mm(25.0, 20.0)]));
    let crossed = copper_area(&["*.Cu"], rectangle([20.0, 1.0], [50.0, 9.0]));
    let elsewhere = copper_area(&["*.Cu"], rectangle([20.0, 40.0], [50.0, 50.0]));
    let whole = |area: &Area| vec![Region { outline: area.outline.clone(), holes: Vec::new() }];
    let on_layers = CopperLayer::stack(4).flat_map(|layer| [(&crossed, layer), (&elsewhere, layer)]);
    state.areas = on_layers.map(|(area, layer)| Arc::new(filled(area, layer, whole(area)))).collect();
    board_model.areas.extend([&crossed, &elsewhere].map(|area| Arc::new(area.clone())));
    state.board = Arc::new(board_model);
    let edge = vec![mm(0.0, 0.0), mm(60.0, 0.0), mm(60.0, 60.0), mm(0.0, 60.0)];
    state.outline = Outline::Closed { edge, cutouts: Vec::new() };
    let before = board(&state, &everything());
    let known: BTreeMap<String, Mark> = before.pieces.iter().map(|piece| (piece.name.clone(), piece.mark)).collect();
    assert!(before.update_for(&known).pieces.is_empty());

    for layer in CopperLayer::stack(4) {
        let mut changed = state.clone();
        let new = track("SDA", layer, &[mm(30.0, 5.0), mm(35.0, 5.0)]);
        Arc::make_mut(&mut changed.board).tracks.extend(new.clone());
        // The filler makes room for it in the area that it crosses. The others keep their marks.
        let is_crossed = |filled: &&mut Arc<FilledArea>| filled.layer == layer && filled.area == crossed.id;
        let copper = Arc::make_mut(changed.areas.iter_mut().find(is_crossed).unwrap());
        copper.pieces[0].holes.push(rectangle([29.7, 4.7], [35.3, 5.3]).into_iter().rev().collect());
        copper.mark += 1;

        let after = board(&changed, &everything());
        let update = after.update_for(&known);
        let new_names: Vec<&str> = update.pieces.iter().map(|piece| piece.name.as_str()).collect();
        let area_name = format!("{layer}/{}", BoardItem::Area(crossed.id));
        assert_eq!(new_names, [area_name, format!("{layer}/tracks")]);
        assert!((area(&update.pieces[0]) - (30.0 * 8.0 - 5.6 * 0.6)).abs() < 1e-3);
        let item = BoardItem::Track(new[0].id).to_string();
        assert_near(&strokes(&update.pieces[1], &item), &[[30.0, 5.0, 35.0, 5.0, 0.2]]);
        assert_eq!(update.view, before.view);
    }
}

#[test]
fn the_same_board_gives_the_same_marks() {
    let sample = every_circuit_item();
    let footprints = ["R_0603", "Pins_1x02"].map(|name| lay(Footprint::clone(sample.footprint(name)), mm(20.0, 20.0)));
    let state = BoardState { board: Arc::new(every_board_item(&sample)), ..with_footprints(footprints) };
    let marks = || {
        let scene = board(&state, &everything());
        scene.pieces.iter().map(|piece| (piece.name.clone(), piece.mark)).collect::<Vec<_>>()
    };
    assert_eq!(marks(), marks());
}

#[test]
fn t_flat_08_open_connections_have_the_name_of_their_net_and_a_cross_between_layers() {
    let mut state = empty_state();
    let open = |net: &str, from, to| {
        let items = [CopperLayer::FRONT, CopperLayer::BACK].map(|_| BoardItem::Track(TrackId::new()));
        OpenConnection { net: net.into(), from, to, items }
    };
    let (place, beside) = (mm(10.0, 10.0), mm(20.0, 10.0));
    state.open_connections = vec![open("SDA", place, place), open("5V: main", place, beside)];
    let scene = board(&state, &showing(&[]));
    let lines = piece(&scene, "open connections");
    assert_eq!((lines.color, items(lines)), ([0, 97, 112, 255], vec!["open:SDA", "open:5V: main"]));
    assert_near(&strokes(lines, "open:SDA"), &[[9.8, 9.8, 10.2, 10.2, 0.0], [9.8, 10.2, 10.2, 9.8, 0.0]]);
    assert_near(&strokes(lines, "open:5V: main"), &[[10.0, 10.0, 20.0, 10.0, 0.0]]);
}

#[test]
fn the_view_holds_everything_that_is_drawn() {
    let edge = vec![mm(0.0, 0.0), mm(100.0, 0.0), mm(100.0, 60.0), mm(0.0, 60.0)];
    let cutout = vec![mm(10.0, 10.0), mm(20.0, 10.0), mm(20.0, 20.0)];
    let outline = Outline::Closed { edge, cutouts: vec![cutout] };
    let outlined = BoardState { outline, ..empty_state() };
    let mut beside = outlined.clone();
    Arc::make_mut(&mut beside.board).tracks = track("SDA", CopperLayer::FRONT, &[mm(110.0, 30.0), mm(119.9, 30.0)]);
    let cases = [
        ("nothing", empty_state(), "Edge.Cuts", [-50.0, -40.0, 50.0, 40.0]),
        // The line of the edge is 0.05 mm wide, and a twentieth of the larger side is added.
        ("an outline", outlined.clone(), "Edge.Cuts", [-5.0275, -5.0275, 105.0275, 65.0275]),
        ("an outline that is hidden", outlined, "F.Cu", [-5.0, -5.0, 105.0, 65.0]),
        ("something beside it", beside.clone(), "F.Cu", [-6.0, -6.0, 126.0, 66.0]),
        ("something hidden beside it", beside, "B.Cu", [-5.0, -5.0, 105.0, 65.0]),
    ];
    for (name, state, layer, [left, bottom, right, top]) in cases {
        let scene = board(&state, &showing(&[layer]));
        let View { min, max } = scene.view;
        let is_near =
            [min[0], min[1], max[0], max[1]].iter().zip([left, bottom, right, top]).all(|(a, b)| (a - b).abs() < 1e-4);
        assert!(is_near, "{name}: {:?}", scene.view);
        assert_eq!(scene.background, [0, 16, 35, 255]);
    }
    let scene =
        board(&BoardState { outline: Outline::Missing { reason: String::new() }, ..empty_state() }, &everything());
    assert!(scene.pieces.is_empty());
}

#[test]
fn the_outline_is_drawn_with_its_cutouts() {
    let edge = vec![mm(0.0, 0.0), mm(100.0, 0.0), mm(0.0, 60.0)];
    let cutout = vec![mm(10.0, 10.0), mm(20.0, 10.0), mm(20.0, 20.0)];
    let state = BoardState { outline: Outline::Closed { edge, cutouts: vec![cutout] }, ..empty_state() };
    let scene = board(&state, &showing(&["Edge.Cuts"]));
    let expected = [
        [0.0, 0.0, 100.0, 0.0, 0.05],
        [100.0, 0.0, 0.0, 60.0, 0.05],
        [0.0, 60.0, 0.0, 0.0, 0.05],
        [10.0, 10.0, 20.0, 10.0, 0.05],
        [20.0, 10.0, 20.0, 20.0, 0.05],
        [20.0, 20.0, 10.0, 10.0, 0.05],
    ];
    assert_near(&strokes(piece(&scene, "Edge.Cuts/outline"), ""), &expected);
}
