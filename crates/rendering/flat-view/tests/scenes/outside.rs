//! What is seen of a finished board from outside: the same as `board` draws, and nothing else.

use std::{fs, io, iter, ops::Range, sync::Arc};

use allsmith_copper_filler::{Ground, fill};
use allsmith_copper_geometry::testing::{self, Scene, layers, long, placed, points, round, size};
use allsmith_doc_model::Project;
use allsmith_electronics_builder::{ElectronicsState, update};
use allsmith_electronics_model::{
    testing::{chip, header, via},
    *,
};
use allsmith_electronics_state::{BoardItem, BoardState, OpenConnection, Outline, PlacedFootprint};
use allsmith_flat_scene::Piece;
use allsmith_flat_view::{BoardView, OuterSide, board, outside};
use allsmith_kicad_format::{
    read_project,
    testing::{kicad, no_models},
};

use crate::support::{
    boards::{copper_area, empty_state, everything, keepout_area, lay, rectangle, with_footprints},
    mm,
};

type Place = [f64; 2];

const PLACES: u32 = 2_000;
/// In millimetres. This close to a round edge, straight pieces can lie on the other side of a place.
const NEAR: f64 = 0.006;

#[test]
fn t_flat_06_what_is_seen_lies_where_the_board_is_drawn() {
    let state = small_board();
    assert_drawn_alike(&state, 0.05);
    let [front, back] = outside(&state);
    for side in [&front, &back] {
        let all = [&side.copper, &side.openings, &side.printing, &side.via_holes];
        assert!(all.iter().all(|outlines| !outlines.is_empty()), "there is something of every kind on both sides");
    }
    assert!(front.copper.iter().any(|outline| area(outline) < 0.0), "the copper of an area goes around holes");
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_flat_06_a_real_board_with_four_layers_is_seen_as_it_is_drawn() {
    let state = real_board("openair-max", "One-Air-Max");
    assert_eq!(state.board.copper_layers, 4);
    assert!(state.areas.len() > 10 && state.footprints.len() > 50, "this is a real board");
    assert_drawn_alike(&state, 0.2);
}

#[test]
fn t_flat_07_what_cannot_be_seen_on_a_finished_board_is_left_out() {
    let line = |layer: Layer| LayerDrawing {
        layer,
        shape: Shape::Lines { points: vec![mm(1.0, 1.0), mm(9.0, 1.0)] },
        width: long(0.2),
        filled: false,
    };
    let is_seen = |layer: &Layer| match layer {
        Layer::Copper(copper) => copper.side().is_some(),
        Layer::Mask(_) | Layer::Print(_) => true,
        _ => false,
    };
    let unseen: Vec<LayerDrawing> = everything().layers.iter().filter(|layer| !is_seen(layer)).map(line).collect();
    assert!(unseen.len() > 80, "inner copper, paste and all layers for people: {}", unseen.len());

    let mut only_paste = chip("Paste");
    only_paste.pads.iter_mut().for_each(|pad| pad.layers = layers(&["F.Paste", "B.Paste", "In1.Cu"]));
    only_paste.reference_text.place.hidden = true;
    only_paste.drawings = unseen.clone();
    let inner = |number: u8| CopperLayer::inner(number).unwrap();
    let mut model = Board::clone(&empty_state().board);
    model.drawings = unseen.into_iter().map(on_board).collect();
    // Without a width there is nothing to make, although lines are drawn as thin as the screen allows.
    let without_width = [Layer::Print(Side::Front), Layer::Copper(CopperLayer::BACK), Layer::Mask(Side::Front)];
    model.drawings.extend(without_width.map(|layer| on_board(LayerDrawing { width: Length::ZERO, ..line(layer) })));
    model.tracks = testing_track(inner(1));
    model.vias = vec![Arc::new(Via { from: inner(1), to: inner(2), ..Via::clone(&via("SDA", mm(3.0, 3.0))) })];
    let ground = rectangle([0.0, 0.0], [20.0, 20.0]);
    model.areas = vec![
        Arc::new(copper_area(&["*.Cu"], ground.clone())),
        Arc::new(keepout_area(&["*.Cu", "F.Mask", "F.SilkS"], ground.clone())),
    ];
    model.openings.covers_vias = [false; 2];
    let paste = placed(only_paste, mm(10.0, 10.0), 0, Side::Front);
    let item = BoardItem::Pad { owner: paste.owner, index: 0 };
    let state = BoardState {
        board: Arc::new(model),
        outline: Outline::Closed { edge: ground, cutouts: vec![rectangle([2.0, 2.0], [4.0, 4.0])] },
        footprints: vec![Arc::new(PlacedFootprint { copper_layers: 4, ..paste })],
        open_connections: vec![OpenConnection {
            net: "SDA".into(),
            from: mm(1.0, 1.0),
            to: mm(9.0, 9.0),
            items: [item; 2],
        }],
        ..empty_state()
    };
    assert!(board(&state, &everything()).pieces.len() > 80, "all of it is drawn in 2D");
    assert_eq!(outside(&state), [OuterSide::default(), OuterSide::default()]);
}

#[test]
fn t_flat_07_a_component_that_waits_beside_the_board_leaves_nothing_on_it() {
    let lying = |is_placed: bool| PlacedFootprint { is_placed, ..lay(chip("R"), mm(10.0, 10.0)) };
    let nothing = [OuterSide::default(), OuterSide::default()];
    assert_ne!(outside(&with_footprints([lying(true)])), nothing);
    assert_eq!(outside(&with_footprints([lying(false)])), nothing);
}

#[test]
fn t_flat_07_a_via_without_a_ring_has_only_a_hole() {
    let mut state = empty_state();
    let via = via("SDA", mm(5.0, 5.0));
    state.bare_vias = [(via.id, layers(&["F.Cu"]))].into();
    Arc::make_mut(&mut state.board).vias = vec![via];
    let [front, back] = outside(&state);
    assert_eq!((front.copper.len(), front.via_holes.len()), (0, 1));
    assert_eq!((back.copper.len(), back.via_holes.len()), (1, 1));
}

#[test]
fn holes_are_seen_on_the_sides_that_their_vias_reach() {
    let mut state = empty_state();
    let through = via("SDA", mm(5.0, 5.0));
    let blind = Via { from: CopperLayer::inner(2).unwrap(), ..Via::clone(&via("SDA", mm(8.0, 5.0))) };
    Arc::make_mut(&mut state.board).vias = vec![through, Arc::new(blind)];
    let [front, back] = outside(&state);
    assert_eq!((front.via_holes.len(), back.via_holes.len()), (1, 2));
    for (hole, expected) in back.via_holes.iter().zip([mm(5.0, 5.0), mm(8.0, 5.0)]) {
        let bounds = Bounds::of(hole.iter().copied()).unwrap();
        assert_eq!((bounds.center(), bounds.width(), bounds.height()), (expected, 300_000, 300_000));
        assert!(area(hole) > 0.0, "it runs counterclockwise");
    }
}

fn on_board(drawing: LayerDrawing) -> Arc<BoardDrawing> {
    Arc::new(BoardDrawing { id: MarkId::new(), drawing, net: None })
}

fn testing_track(layer: CopperLayer) -> Vec<Arc<Track>> {
    allsmith_electronics_model::testing::track("SDA", layer, &[mm(1.0, 5.0), mm(9.0, 5.0)])
}

/// 40 by 30 mm with something of every kind on both sides.
fn small_board() -> BoardState {
    let mut scene = Scene::new(4);
    scene.edge(&testing::rectangle([0.0, 0.0], [40.0, 30.0]), &[]);
    let ground = scene.area_of("GND", &["F&B.Cu"], &testing::rectangle([1.0, 1.0], [39.0, 29.0]));
    ground.cutouts = vec![points(&testing::rectangle([4.0, 20.0], [12.0, 26.0]))];
    scene.area_of("SDA", &["F.Cu"], &testing::rectangle([5.0, 21.0], [11.0, 25.0]));

    let narrower = PadRules { mask_margin: Some(Length::from_um(-150)), ..PadRules::default() };
    let mut star = chip("Star");
    // It crosses itself, and what lies in its middle belongs to it.
    let corners = [[0.0, 2.0], [1.2, -1.6], [-1.9, 0.6], [1.9, 0.6], [-1.2, -1.6]];
    let drawing = PadDrawing { shape: testing::polygon(&corners), width: Length::ZERO, filled: true };
    star.pads[0].shape = PadShape::Custom { base: PadBase::Circle, size: size(0.5, 0.5), drawings: vec![drawing] };
    star.pads[1].rules = narrower;
    let mut wide = header("Wide");
    wide.pads[0].rules = narrower;
    wide.pads[1].shape = PadShape::Oval { size: size(3.0, 1.7) };
    wide.drawings.push(LayerDrawing {
        layer: Layer::Print(Side::Front),
        shape: testing::polygon(&[[-3.0, -3.0], [3.0, -3.0], [3.0, 3.0], [0.0, 0.5], [-3.0, 3.0]]),
        width: long(0.15),
        filled: true,
    });
    for (footprint, at, angle, side) in [
        (star.clone(), [8.0, 6.0], 30, Side::Front),
        (star, [16.0, 7.0], 200, Side::Back),
        (wide.clone(), [24.0, 8.0], 75, Side::Front),
        (wide, [33.0, 9.0], -40, Side::Back),
        (chip("R"), [25.0, 22.0], 90, Side::Back),
        (chip("R"), [30.0, 22.0], 0, Side::Front),
    ] {
        let [x, y] = at;
        scene.footprint(placed(footprint, mm(x, y), angle, side));
    }
    let pad = testing::surface_pad(round(2.0));
    scene.pad_of("GND", pad, [8.0, 23.0], Side::Front);
    for (layer, from, to) in [
        ("F.Cu", [3.0, 14.0], [30.0, 16.0]),
        ("F.Cu", [15.0, 20.0], [15.0, 28.0]),
        ("B.Cu", [3.0, 16.0], [30.0, 14.0]),
        ("In1.Cu", [3.0, 18.0], [30.0, 18.0]),
    ] {
        scene.track(layer, from, to);
    }
    scene.via([30.0, 14.0], "F.Cu", "B.Cu");
    scene.via([30.0, 18.0], "In1.Cu", "B.Cu");
    let shape = Shape::Circle { center: mm(35.0, 23.0), radius: long(2.0) };
    scene.drawing("F.Mask", shape.clone(), 0.3, false);
    scene.drawing("B.Mask", shape, 0.0, true);
    for (text, layer, angle) in [("Rev 2", "F.SilkS", 0), ("Ω 47", "B.SilkS", 45), ("TOP", "F.Cu", 90)] {
        let angle = Angle::from_degrees(angle);
        let place = TextPlace { at: mm(20.0, 25.0), angle, style: TextStyle::BOARD, hidden: false };
        let text = LayerText { layer: layer.parse().unwrap(), text: text.into(), place };
        scene.board.texts.push(Arc::new(BoardText { id: MarkId::new(), text }));
    }
    scene.board.openings =
        Openings { mask_margin: Length::from_um(100), covers_vias: [true, false], ..Openings::default() };

    let copper = scene.copper();
    let Scene { board, outline, footprints } = scene;
    let ground = Ground { board: &board, outline: &outline, footprints: &footprints, copper: &copper };
    let areas = fill(&ground, &[], &|| true).unwrap();
    assert!(areas.iter().all(|area| !area.pieces.is_empty()), "every area has copper");
    BoardState { board: Arc::new(board), outline, footprints, areas, ..empty_state() }
}

/// One of KiCad's demo boards without its schematic, so that every footprint belongs to the board.
fn real_board(folder: &str, name: &str) -> Arc<BoardState> {
    let folder = kicad().join("share/kicad/demos").join(folder);
    let file = |path: &str| match fs::read(folder.join(path)) {
        _ if path.ends_with(".kicad_sch") => Ok(None),
        Ok(contents) => Ok(Some(contents)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    };
    let read = read_project(name, &file, &no_models).unwrap().item;
    let board = Arc::new(read.board.expect("the project has a board"));
    let mut project = Project::new("Demo");
    project.footprints = read.footprints.into_iter().map(Arc::new).collect();
    project.boards.push(Arc::clone(&board));
    let state = update(&project, &ElectronicsState::default(), &|_, _| Err("there is no sketch".to_owned()));
    Arc::clone(state.boards[&board.id].settle(&|| true).expect("the result is wanted"))
}

/// `most_near` is the part of the places that may lie too close to an edge to be told apart.
#[track_caller]
fn assert_drawn_alike(state: &BoardState, most_near: f64) {
    let Outline::Closed { edge, .. } = &state.outline else { panic!("the board has an edge") };
    let places = places(Bounds::of(edge.iter().copied()).unwrap());
    for (side, seen) in [Side::Front, Side::Back].into_iter().zip(outside(state)) {
        for (layer, outlines) in [
            (Layer::Copper(side.copper()), &seen.copper),
            (Layer::Mask(side), &seen.openings),
            (Layer::Print(side), &seen.printing),
        ] {
            let view = BoardView { layers: iter::once(layer).collect(), top: None, open_connections: false };
            let scene = board(state, &view);
            let is_of_layer = |piece: &&Arc<Piece>| {
                let only_for_people = ["area outlines", "keep-outs"].iter().any(|kind| piece.name.ends_with(kind));
                piece.name.starts_with(&format!("{layer}/")) && !only_for_people
            };
            let drawn = drawn(&places, scene.pieces.iter().filter(is_of_layer));
            let found = around(&places, outlines);
            for ((place, is_drawn), (turns, is_near)) in places.iter().zip(&drawn).zip(&found) {
                assert!(*is_near || *is_drawn == (*turns != 0), "{layer} at {place:?}: {is_drawn}, {turns} turns");
                assert!(*is_near || *turns >= 0, "{layer} at {place:?}: {turns} turns, so a hole lies over nothing");
            }
            let count = |wanted: &dyn Fn(usize) -> bool| (0..places.len()).filter(|index| wanted(*index)).count();
            let near = count(&|index| found[index].1) as f64 / places.len() as f64;
            assert!(near < most_near, "{layer}: {near} of all places are too close to an edge");
            let covered = count(&|index| drawn[index]);
            assert!(covered > 0 && covered < places.len(), "{layer}: {covered} places are covered");
        }
    }
}

/// Spread evenly without a pattern, from left to right.
fn places(bounds: Bounds) -> Vec<Place> {
    let part = |index: u32, base: u32| {
        let (mut rest, mut step, mut sum) = (index, 1.0, 0.0);
        while rest > 0 {
            step /= f64::from(base);
            sum += step * f64::from(rest % base);
            rest /= base;
        }
        sum
    };
    let [left, bottom] = bounds.min.mm();
    let [right, top] = bounds.max.mm();
    let place = |index| [left + part(index, 2) * (right - left), bottom + part(index, 3) * (top - bottom)];
    let mut places: Vec<Place> = (1..=PLACES).map(place).collect();
    places.sort_by(|a, b| a[0].total_cmp(&b[0]));
    places
}

/// The places between two upright lines, which stand in any order.
fn between(places: &[Place], a: f64, b: f64, further: f64) -> Range<usize> {
    let (from, to) = (a.min(b) - further, a.max(b) + further);
    places.partition_point(|place| place[0] < from)..places.partition_point(|place| place[0] <= to)
}

fn distance([x1, y1]: Place, [x2, y2]: Place, [x, y]: Place) -> f64 {
    let (dx, dy) = (x2 - x1, y2 - y1);
    let along = (((x - x1) * dx + (y - y1) * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
    (x1 + along * dx - x).hypot(y1 + along * dy - y)
}

/// Whether something with an area is drawn at each place.
fn drawn<'a>(places: &[Place], pieces: impl Iterator<Item = &'a Arc<Piece>>) -> Vec<bool> {
    let mut is_drawn = vec![false; places.len()];
    for piece in pieces {
        for stroke in &piece.strokes {
            let [x1, y1, x2, y2, width] = stroke.map(f64::from);
            for index in between(places, x1, x2, width / 2.0) {
                is_drawn[index] |= distance([x1, y1], [x2, y2], places[index]) < width / 2.0;
            }
        }
        for triangle in &piece.triangles {
            let corners = triangle.map(|index| piece.corners[index as usize].map(f64::from));
            let xs = corners.map(|[x, _]| x);
            let (left, right) = (xs[0].min(xs[1]).min(xs[2]), xs[0].max(xs[1]).max(xs[2]));
            for index in between(places, left, right, 0.0) {
                let [x, y] = places[index];
                let sides = [[0, 1], [1, 2], [2, 0]].map(|[from, to]| {
                    let ([x1, y1], [x2, y2]) = (corners[from], corners[to]);
                    (x2 - x1) * (y - y1) - (y2 - y1) * (x - x1)
                });
                is_drawn[index] |= sides.iter().all(|side| *side >= 0.0) || sides.iter().all(|side| *side <= 0.0);
            }
        }
    }
    is_drawn
}

/// How often the outlines go around each place, and whether one of them comes close to it.
fn around(places: &[Place], outlines: &[Vec<Point>]) -> Vec<(i32, bool)> {
    let mut found = vec![(0, false); places.len()];
    for outline in outlines {
        for (from, to) in outline.iter().zip(outline.iter().cycle().skip(1)) {
            let (from, to) = (from.mm(), to.mm());
            for index in between(places, from[0], to[0], NEAR) {
                let [x, y] = places[index];
                let (turns, is_near) = &mut found[index];
                *is_near |= distance(from, to, [x, y]) < NEAR;
                let is_below = || from[1] + (x - from[0]) / (to[0] - from[0]) * (to[1] - from[1]) < y;
                match (from[0] <= x, to[0] <= x) {
                    (true, false) if is_below() => *turns += 1,
                    (false, true) if is_below() => *turns -= 1,
                    _ => {}
                }
            }
        }
    }
    found
}

/// In square millimetres, above zero when it runs counterclockwise.
fn area(outline: &[Point]) -> f64 {
    let corners: Vec<Place> = outline.iter().map(|corner| corner.mm()).collect();
    let next = corners.iter().cycle().skip(1);
    corners.iter().zip(next).map(|([x1, y1], [x2, y2])| (x1 * y2 - x2 * y1) / 2.0).sum()
}
