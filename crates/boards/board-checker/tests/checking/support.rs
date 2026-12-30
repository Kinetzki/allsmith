use std::sync::Arc;

use allsmith_board_checker::check;
use allsmith_copper_geometry::{
    Copper,
    testing::{Scene, long, mm, pad, points, rectangle, round, size},
};
use allsmith_electronics_model::{Area, PadKind, PadShape, Point, Quantity, Region, Side, Track, Via};
use allsmith_electronics_state::{BoardItem, BoardProblem, BoardRule, BoardState, FilledArea, PlacedFootprint, Sizes};

/// 100 x 100 mm.
pub fn board() -> Scene {
    let mut scene = Scene::new(2);
    scene.edge(&rectangle([0.0, 0.0], [100.0, 100.0]), &[]);
    scene
}

pub fn state(scene: &Scene) -> (BoardState, Copper) {
    state_with(scene, Vec::new())
}

/// Nothing here fills areas, so tests that need their copper bring it along.
pub fn state_with(scene: &Scene, areas: Vec<Arc<FilledArea>>) -> (BoardState, Copper) {
    let copper = scene.copper().with_areas(&areas);
    let state = BoardState {
        board: Arc::new(scene.board.clone()),
        outline: scene.outline.clone(),
        footprints: scene.footprints.clone(),
        open_connections: copper.open_connections(),
        areas,
        bare_vias: copper.bare_vias().clone(),
        problems: Vec::new(),
        is_settled: false,
    };
    (state, copper)
}

/// Of all rules but those about loose ends and open connections, which hardly any of the boards here gets right.
pub fn problems(scene: &Scene) -> Vec<BoardProblem> {
    let is_left_out =
        |rule| matches!(rule, BoardRule::TrackDangling | BoardRule::ViaDangling | BoardRule::UnconnectedItems);
    let (state, copper) = state(scene);
    check(&state, &copper).into_iter().filter(|problem| !is_left_out(problem.rule)).collect()
}

pub fn of_rule(scene: &Scene, rule: BoardRule) -> Vec<BoardProblem> {
    of_rule_with(scene, Vec::new(), rule)
}

pub fn of_rule_with(scene: &Scene, areas: Vec<Arc<FilledArea>>, rule: BoardRule) -> Vec<BoardProblem> {
    let (state, copper) = state_with(scene, areas);
    check(&state, &copper).into_iter().filter(|problem| problem.rule == rule).collect()
}

pub fn texts(problems: &[BoardProblem]) -> Vec<&str> {
    problems.iter().map(|problem| &*problem.text).collect()
}

pub fn rules(problems: &[BoardProblem]) -> Vec<BoardRule> {
    problems.iter().map(|problem| problem.rule).collect()
}

/// In millimetres.
pub fn sizes(measured: f64, needed: f64) -> Sizes {
    Sizes { measured: long(measured), needed: long(needed) }
}

pub fn ampere(current: f64) -> Quantity {
    Quantity::try_from(current).unwrap()
}

/// Every net carries this much.
pub fn carrying(scene: &mut Scene, current: f64) {
    scene.board.rules.default.current = Some(ampere(current));
}

pub fn last_track(scene: &mut Scene) -> &mut Track {
    scene.board.tracks.last_mut().map(Arc::make_mut).expect("one was just added")
}

pub fn last_via(scene: &mut Scene) -> &mut Via {
    scene.board.vias.last_mut().map(Arc::make_mut).expect("one was just added")
}

pub fn last_footprint(scene: &mut Scene) -> &mut PlacedFootprint {
    scene.footprints.last_mut().map(Arc::make_mut).expect("one was just added")
}

/// A round hole for a screw, 1 mm wide, without a net.
pub fn bare_hole(scene: &mut Scene, at: [f64; 2]) -> BoardItem {
    let hole = scene.pad(pad(PadKind::Hole, Point::ORIGIN, round(1.0), &["F.Cu", "B.Cu"]), at, Side::Front);
    last_footprint(scene).nets = vec![None];
    hole
}

/// 1 mm wide and 3 mm high around (20, 20).
pub fn bare_slot(scene: &mut Scene) -> BoardItem {
    let hole = bare_hole(scene, [20.0, 20.0]);
    let slot = size(1.0, 3.0);
    let mut footprint = (*last_footprint(scene).footprint).clone();
    (footprint.pads[0].shape, footprint.pads[0].hole) = (PadShape::Oval { size: slot }, Some(slot));
    last_footprint(scene).footprint = footprint.into();
    hole
}

/// Two components are compared in the order of their ids, which is not the same in every run.
pub fn swap_owners(scene: &mut Scene) {
    let [first, second] = &mut scene.footprints[..] else { panic!("there are not two components") };
    std::mem::swap(&mut Arc::make_mut(first).owner, &mut Arc::make_mut(second).owner);
}

pub fn at(x: f64, y: f64) -> Point {
    mm(x, y)
}

pub fn region(outline: &[[f64; 2]], holes: &[&[[f64; 2]]]) -> Region {
    Region { outline: points(outline), holes: holes.iter().map(|hole| points(hole)).collect() }
}

pub fn filled(area: &Area, layer: &str, pieces: Vec<Region>) -> Arc<FilledArea> {
    Arc::new(FilledArea {
        area: area.id,
        layer: layer.parse().unwrap(),
        net: area.kind.net().cloned(),
        pieces,
        islands: Vec::new(),
        mark: 0,
    })
}
