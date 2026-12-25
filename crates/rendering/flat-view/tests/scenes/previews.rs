//! Pictures of single parts.

use std::sync::Arc;

use allsmith_electronics_model::{
    testing::{Sample, chip, controller, header, supply, two_pins},
    *,
};
use allsmith_electronics_state::PlacedFootprint;
use allsmith_flat_scene::{FlatScene, Piece, View};
use allsmith_flat_view::{BoardView, board, footprint, symbol};

use crate::support::{
    around, assert_near, assert_reads,
    boards::{everything, lay, with_footprints},
    counted, items, mm, names,
    pages::{self, PEN, component, first_page, pen_strokes},
    piece, strokes,
};

/// The item of every stroke and every triangle.
fn owners(piece: &Piece) -> Vec<Option<&str>> {
    piece.stroke_items.iter().chain(&piece.triangle_items).map(|[item]| piece.item(*item)).collect()
}

/// Everything lies in the view, with a little room around it.
#[track_caller]
fn assert_in_view(scene: &FlatScene) {
    let corners = scene.pieces.iter().flat_map(|piece| &piece.corners).map(|[x, y]| [*x, *y, *x, *y, 0.0]);
    let strokes = scene.pieces.iter().flat_map(|piece| &piece.strokes).copied();
    let drawn: Vec<_> = strokes.chain(corners).map(|line| line.map(f64::from)).collect();
    let [left, bottom, right, top] = around(&drawn);
    let size = (right - left).max(top - bottom);
    let View { min, max } = scene.view;
    for room in [left - min[0], bottom - min[1], max[0] - right, max[1] - top] {
        assert!((0.02 * size..0.1 * size).contains(&room), "{room} mm around {size} mm");
    }
}

#[test]
fn a_symbol_stands_at_the_origin_with_its_prefix_and_value() {
    let scene = symbol(&two_pins("R", "R"), 1, Turn::None, false);
    let expected = [
        ("pins/lines", "pin:1", (1, 0)),
        ("pins/lines", "pin:2", (1, 0)),
        ("pins/numbers", "pin:1", (pen_strokes("1"), 0)),
        ("pins/numbers", "pin:2", (pen_strokes("2"), 0)),
        ("symbols/bodies", "", (0, 2)),
        ("symbols/lines", "", (4, 0)),
        ("symbols/references", "", (pen_strokes("R?"), 0)),
        ("symbols/values", "", (pen_strokes("R"), 0)),
    ];
    let expected = expected.map(|(piece, item, count)| ((piece.to_owned(), item.to_owned()), count));
    assert_eq!(counted(&scene), expected.into());
    let pins = piece(&scene, "pins/lines");
    assert_near(&strokes(pins, "pin:1"), &[[0.0, 2.54, 0.0, 3.81, PEN]]);
    assert_near(&strokes(pins, "pin:2"), &[[0.0, -2.54, 0.0, -3.81, PEN]]);
    assert_reads(&strokes(piece(&scene, "symbols/references"), ""), "R?", Angle::ZERO, TextStyle::PAGE);
    assert_reads(&strokes(piece(&scene, "symbols/values"), ""), "R", Angle::ZERO, TextStyle::PAGE);
    assert_eq!(scene.background, [245, 244, 239, 255]);
    assert_in_view(&scene);
}

#[test]
fn each_unit_is_drawn_alone() {
    let mut several = controller();
    let pins = several.units[0].pins.clone();
    let unit = |pins: &[Pin]| SymbolUnit { pins: pins.to_vec(), ..SymbolUnit::default() };
    several.units = vec![unit(&pins[..2]), unit(&pins[2..4]), unit(&pins[4..])];
    let cases = [(1, "U?A", vec!["pin:1", "pin:2"]), (2, "U?B", vec!["pin:3", "pin:4"]), (3, "U?C", vec!["pin:5"])];
    for (unit, reference, pins) in cases {
        let scene = symbol(&several, unit, Turn::None, false);
        assert_eq!(items(piece(&scene, "pins/lines")), pins);
        assert_reads(&strokes(piece(&scene, "symbols/references"), ""), reference, Angle::ZERO, TextStyle::PAGE);
        assert_in_view(&scene);
    }
    for missing in [0, 4, u16::MAX] {
        assert!(symbol(&several, missing, Turn::None, false).pieces.is_empty());
    }
}

#[test]
fn a_symbol_looks_as_on_a_page_in_every_position() {
    for turn in [Turn::None, Turn::Quarter, Turn::Half, Turn::ThreeQuarters] {
        for mirrored in [false, true] {
            let mut sample = Sample::new().with("MCU", &["U?"]);
            let pins = &mut pages::symbol(&mut sample, "MCU").units[0].pins;
            pins[3].shape = PinShape::InvertedClock;
            let beneath = Pin { number: "6".into(), ..pins[1].clone() };
            pins.push(beneath);
            let on_page = component(&mut sample, "U?");
            on_page.value = "MCU".into();
            (on_page.units[0].turn, on_page.units[0].mirrored) = (turn, mirrored);
            let [x, y] = on_page.units[0].at.mm();
            let of_component = format!("pin:{}:", sample.id_of("U?"));

            let page = first_page(&sample);
            let alone = symbol(sample.symbol("MCU"), 1, turn, mirrored);
            assert_eq!(names(&page), [vec!["paper"], names(&alone)].concat());
            for (there, here) in page.pieces[1..].iter().zip(&alone.pieces) {
                assert_eq!((there.color, &there.triangles), (here.color, &here.triangles));
                let moved = |line: &[f32; 5]| {
                    let [x1, y1, x2, y2, pen] = line.map(f64::from);
                    [x1 - x, y1 - y, x2 - x, y2 - y, pen]
                };
                let lines: Vec<_> = there.strokes.iter().map(moved).collect();
                assert_near(&here.strokes.iter().map(|line| line.map(f64::from)).collect::<Vec<_>>(), &lines);
                let corners: Vec<_> =
                    there.corners.iter().map(|[a, b]| [f64::from(*a) - x, f64::from(*b) - y]).collect();
                assert_near(&here.corners.iter().map(|corner| corner.map(f64::from)).collect::<Vec<_>>(), &corners);
                let number =
                    |item: Option<&str>| item.and_then(|name| Some(name.strip_prefix(&of_component)?.to_owned()));
                let own = |item: Option<&str>| item.map(|name| name.strip_prefix("pin:").unwrap().to_owned());
                assert_eq!(
                    owners(there).into_iter().map(number).collect::<Vec<_>>(),
                    owners(here).into_iter().map(own).collect::<Vec<_>>()
                );
            }
            assert_in_view(&alone);
        }
    }
}

#[test]
fn a_supply_shows_its_name_but_no_reference() {
    let scene = symbol(&supply("+3V3"), 1, Turn::None, false);
    assert!(!names(&scene).contains(&"symbols/references"));
    assert_reads(&strokes(piece(&scene, "symbols/values"), ""), "+3V3", Angle::ZERO, TextStyle::PAGE);
    assert_eq!(items(piece(&scene, "pins/lines")), ["pin:1"]);
}

#[test]
fn a_footprint_looks_as_on_the_front_of_a_board() {
    let mut drawn = header("Pins_1x02");
    drawn.pads.extend(chip("R_0603").pads);
    let forbids = Forbidden { vias: true, ..Forbidden::default() };
    let outline = vec![mm(0.0, 0.0), mm(4.0, 0.0), mm(0.0, 4.0)];
    drawn.keepouts = vec![Keepout { layers: LayerSet::ALL_COPPER, outline, forbids }];
    let placed = PlacedFootprint {
        reference: "REF**".into(),
        value: "Pins_1x02".into(),
        copper_layers: 2,
        ..lay(drawn.clone(), Point::ORIGIN)
    };
    let of_footprint = format!("pad:{}:", placed.owner);
    let mut state = with_footprints([placed]);
    Arc::make_mut(&mut state.board).copper_layers = 2;
    let top = Some(Layer::Copper(CopperLayer::FRONT));
    let on_board = board(&state, &BoardView { top, open_connections: false, ..everything() });

    let alone = footprint(&drawn);
    assert_eq!((alone.background, alone.view), (on_board.background, on_board.view));
    let without_numbers: Vec<_> = alone.pieces.iter().filter(|piece| !piece.name.contains("/pad numbers")).collect();
    assert_eq!(without_numbers.len() + 2, alone.pieces.len());
    assert_eq!(without_numbers.iter().map(|piece| piece.name.as_str()).collect::<Vec<_>>(), names(&on_board));
    for (here, there) in without_numbers.into_iter().zip(&on_board.pieces) {
        assert_eq!(here.color, there.color);
        assert_eq!((&here.strokes, &here.corners, &here.triangles), (&there.strokes, &there.corners, &there.triangles));
        let index = |item: Option<&str>| item.and_then(|name| Some(name.strip_prefix(&of_footprint)?.to_owned()));
        let own = |item: Option<&str>| item.map(|name| name.strip_prefix("pad:").unwrap().to_owned());
        assert_eq!(
            owners(there).into_iter().map(index).collect::<Vec<_>>(),
            owners(here).into_iter().map(own).collect::<Vec<_>>()
        );
    }
    assert_eq!(items(piece(&alone, "holes/pads")), ["pad:0", "pad:1"]);
    assert_in_view(&alone);
}

#[test]
fn a_part_with_nothing_on_it_still_has_a_view() {
    let mut bare = two_pins("Nothing", "R");
    bare.units = vec![SymbolUnit::default()];
    (bare.reference_text.hidden, bare.value_text.hidden) = (true, true);
    let mut empty = chip("Nothing");
    (empty.pads, empty.drawings) = (Vec::new(), Vec::new());
    (empty.reference_text.place.hidden, empty.value_text.place.hidden) = (true, true);
    let missing = symbol(&bare, 2, Turn::None, false);
    for scene in [symbol(&bare, 1, Turn::None, false), missing, footprint(&empty)] {
        assert!(scene.pieces.is_empty());
        let View { min, max } = scene.view;
        assert!(min[0] < max[0] && min[1] < max[1]);
    }
}
