use std::sync::Arc;

use allsmith_copper_filler::{Ground, fill};
use allsmith_copper_geometry::testing::Scene;
use allsmith_electronics_model::*;
use allsmith_electronics_state::{BoardItem, BoardState, FilledArea};
use allsmith_flat_view::board;

use crate::support::{
    area, assert_near,
    boards::{copper_area, empty_state, filled, rectangle, showing, with_areas},
    covers, items, mm, names, piece, strokes,
};

#[test]
fn an_area_is_drawn_as_its_pieces_without_its_islands() {
    let hole = |from: [f64; 2], to: [f64; 2]| rectangle(from, to).into_iter().rev().collect::<Vec<_>>();
    let ground = copper_area(&["F.Cu"], rectangle([0.0, 0.0], [30.0, 10.0]));
    let with_holes = Region {
        outline: rectangle([1.0, 1.0], [9.0, 9.0]),
        holes: vec![hole([2.0, 2.0], [4.0, 4.0]), hole([5.0, 5.0], [8.0, 6.0])],
    };
    let whole = Region { outline: rectangle([11.0, 1.0], [14.0, 9.0]), holes: Vec::new() };
    let island = Region { outline: rectangle([20.0, 1.0], [29.0, 9.0]), holes: Vec::new() };
    let copper = filled(&ground, CopperLayer::FRONT, vec![with_holes, whole]);
    let item = BoardItem::Area(ground.id).to_string();
    let state = with_areas([ground], [FilledArea { islands: vec![island], ..copper }]);

    let scene = board(&state, &showing(&["F.Cu"]));
    assert_eq!(names(&scene), [format!("F.Cu/{item}").as_str(), "F.Cu/area outlines"]);
    let copper = &scene.pieces[0];
    assert_eq!((copper.color, items(copper)), ([200, 52, 52, 153], vec![item.as_str()]));
    assert!(copper.strokes.is_empty());
    let expected = 8.0 * 8.0 - 2.0 * 2.0 - 3.0 + 3.0 * 8.0;
    assert!((area(copper) - expected).abs() < 1e-4, "{}", area(copper));
    for (place, is_covered) in [
        ([1.5, 8.0], true),
        ([6.4, 3.3], true),
        ([12.0, 2.0], true),
        ([3.1, 2.9], false),
        ([6.5, 5.5], false),
        ([10.0, 5.0], false),
        ([25.0, 5.0], false),
    ] {
        assert_eq!(covers(copper, place), is_covered, "{place:?}");
    }
}

/// The filler leaves room around tracks, vias and pads, and connects pads with spokes. Areas on real boards are such
/// shapes with hundreds of holes.
#[test]
fn what_the_filler_makes_is_covered_exactly_once() {
    let mut scene = Scene::new(2);
    let edge = [[0.0, 0.0], [60.0, 0.0], [60.0, 40.0], [30.0, 33.0], [0.0, 40.0]];
    scene.edge(&edge, &[]);
    scene.area_of("GND", &["F&B.Cu"], &edge);
    for (column, row) in (0..20).flat_map(|column| (0..11).map(move |row| (column, row))) {
        let net = if (column + row) % 3 == 0 { "GND" } else { "SDA" };
        scene.via_of(net, [2.0 + 2.9 * f64::from(column), 2.0 + 2.8 * f64::from(row)], "F.Cu", "B.Cu");
    }
    for index in 0..30 {
        let y = 1.0 + f64::from(index);
        let layer = if index % 2 == 0 { "F.Cu" } else { "B.Cu" };
        scene.track_of("SCL", layer, mm(1.0 + y, y), mm(25.0 + 0.7 * y, 0.6 * y + 3.0));
    }
    let copper = scene.copper();
    let Scene { board: model, outline, footprints } = scene;
    let ground = Ground { board: &model, outline: &outline, footprints: &footprints, copper: &copper };
    let areas = fill(&ground, &[], &|| true).unwrap();
    let state = BoardState { board: Arc::new(model), outline, footprints, areas, ..empty_state() };

    let scene = board(&state, &showing(&["*.Cu"]));
    assert_eq!(state.areas.len(), 2);
    for filled in &state.areas {
        let holes: usize = filled.pieces.iter().map(|region| region.holes.len()).sum();
        assert!(holes > 50, "there is something to go around: {holes} holes");
        let expected: f64 = filled.pieces.iter().map(Region::area).sum();
        let found = area(piece(&scene, &format!("{}/{}", Layer::Copper(filled.layer), BoardItem::Area(filled.area))));
        assert!((found - expected).abs() < 1e-3, "{:?}: {found} mm² instead of {expected}", filled.layer);
    }
}

#[test]
fn the_outline_of_an_area_shows_on_each_of_its_layers_also_without_copper() {
    let mut ground = copper_area(&["F.Cu", "In1.Cu", "F.Mask"], rectangle([0.0, 0.0], [30.0, 10.0]));
    ground.cutouts = vec![vec![mm(5.0, 5.0), mm(10.0, 5.0), mm(5.0, 8.0)]];
    let item = BoardItem::Area(ground.id).to_string();
    let state = with_areas([ground.clone()], [filled(&ground, CopperLayer::FRONT, Vec::new())]);
    let scene = board(&state, &showing(&["*.Cu", "F.Mask"]));
    let expected = [
        [0.0, 0.0, 30.0, 0.0, 0.0],
        [30.0, 0.0, 30.0, 10.0, 0.0],
        [30.0, 10.0, 0.0, 10.0, 0.0],
        [0.0, 10.0, 0.0, 0.0, 0.0],
        [5.0, 5.0, 10.0, 5.0, 0.0],
        [10.0, 5.0, 5.0, 8.0, 0.0],
        [5.0, 8.0, 5.0, 5.0, 0.0],
    ];
    assert_eq!(names(&scene), ["In1.Cu/area outlines", "F.Mask/openings", "F.Cu/area outlines"]);
    for outlines in &scene.pieces {
        assert_near(&strokes(outlines, &item), &expected);
    }
    assert_eq!(piece(&scene, "F.Cu/area outlines").color, [200, 52, 52, 255]);
    assert!(names(&board(&state, &showing(&["B.Cu"]))).is_empty());
}

#[test]
fn areas_from_before_the_last_change_are_drawn_as_they_are() {
    let ground = copper_area(&["F.Cu"], rectangle([0.0, 0.0], [30.0, 10.0]));
    let region = Region { outline: rectangle([1.0, 1.0], [9.0, 9.0]), holes: Vec::new() };
    let copper = filled(&ground, CopperLayer::FRONT, vec![region]);
    let state = with_areas([ground], [copper]);
    let view = showing(&["F.Cu"]);
    assert_eq!(board(&BoardState { is_settled: false, ..state.clone() }, &view), board(&state, &view));
}
