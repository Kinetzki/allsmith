//! Copper areas: which overlap, stay empty, lead nowhere or hardly reach a pad.

use std::sync::Arc;

use allsmith_copper_geometry::testing::{NET, Scene, layers, pad, points, rectangle, round, size, surface_pad};
use allsmith_electronics_model::{Area, AreaJoin, AreaKind, NetName, PadKind, PadRules, PadShape, Region, Side};
use allsmith_electronics_state::{BoardItem, BoardRule, FilledArea, Severity};

use crate::support::{at, board, last_footprint, of_rule, of_rule_with, texts};

fn region(outline: &[[f64; 2]], holes: &[&[[f64; 2]]]) -> Region {
    Region { outline: points(outline), holes: holes.iter().map(|hole| points(hole)).collect() }
}

fn filled(area: &Area, layer: &str, pieces: Vec<Region>) -> Arc<FilledArea> {
    Arc::new(FilledArea {
        area: area.id,
        layer: layer.parse().unwrap(),
        net: area.kind.net().cloned(),
        pieces,
        islands: Vec::new(),
        mark: 0,
    })
}

#[test]
fn areas_of_one_net_must_not_overlap_unless_one_goes_first() {
    let overlap = |change: fn(&mut Area), from: [f64; 2], to: [f64; 2]| {
        let mut scene = board();
        let first = scene.area(&["F.Cu"], &rectangle([10.0, 10.0], [30.0, 30.0])).id;
        let second = scene.area(&["F.Cu", "B.Cu"], &rectangle(from, to));
        change(second);
        let second = second.id;
        let found = of_rule(&scene, BoardRule::ZonesIntersect);
        for problem in &found {
            assert_eq!(
                (problem.severity, &problem.items),
                (Severity::Error, &[first, second].map(BoardItem::Area).to_vec())
            );
            assert_eq!(
                problem.text,
                "the copper area of SDA and the copper area of SDA overlap, but neither goes first"
            );
        }
        found.first().map(|problem| problem.at)
    };
    let rank = |area: &mut Area| {
        let AreaKind::Copper { priority, .. } = &mut area.kind else { panic!("it is a copper area") };
        *priority = 1;
    };
    let rename = |area: &mut Area| {
        let AreaKind::Copper { net, .. } = &mut area.kind else { panic!("it is a copper area") };
        *net = Some("GND".into());
    };
    let cut = |area: &mut Area| area.cutouts.push(points(&rectangle([5.0, 5.0], [35.0, 35.0])));
    let far = [40.0, 40.0];
    assert_eq!(overlap(|_| {}, [20.0, 25.0], far), Some(at(30.0, 25.0)));
    assert_eq!(overlap(|_| {}, [30.0, 10.0], far), Some(at(30.0, 10.0)), "side by side, as in KiCad");
    assert_eq!(overlap(|_| {}, [15.0, 16.0], [20.0, 20.0]), Some(at(15.0, 16.0)), "within the first one");
    assert_eq!(overlap(|_| {}, [5.0, 5.0], far), Some(at(10.0, 10.0)), "around the first one");
    assert_eq!(overlap(cut, [0.0, 0.0], far), None, "around it, with a cutout");
    assert_eq!(overlap(|_| {}, [30.1, 10.0], far), None, "apart");
    assert_eq!(overlap(rank, [20.0, 25.0], far), None, "with a higher priority");
    assert_eq!(overlap(rename, [20.0, 25.0], far), None, "of another net, which gives way");
    assert_eq!(overlap(|area| area.layers = layers(&["B.Cu"]), [20.0, 25.0], far), None, "on another layer");
}

#[test]
fn areas_overlap_only_where_an_outline_that_crosses_itself_covers_something() {
    let overlaps = |outline: &[[f64; 2]], [x, y]: [f64; 2]| {
        let mut scene = board();
        scene.area(&["F.Cu"], outline);
        scene.area(&["F.Cu"], &rectangle([x - 0.5, y - 0.5], [x + 0.5, y + 0.5]));
        !of_rule(&scene, BoardRule::ZonesIntersect).is_empty()
    };
    // Around its middle twice, and with a loop at a corner that runs the other way round.
    let spiral = [[1.0, 1.0], [9.0, 1.0], [9.0, 9.0], [2.0, 9.0], [2.0, 2.0], [8.0, 2.0], [8.0, 8.0], [1.0, 8.0]];
    let corner = [[1.0, 1.0], [9.0, 1.0], [9.0, 0.0], [7.0, 0.0], [7.0, 7.0], [1.0, 7.0]].map(|[x, y]| [x, y + 1.0]);
    assert!(overlaps(&spiral, [5.0, 5.0]));
    assert!(overlaps(&corner, [4.0, 5.0]) && !overlaps(&corner, [8.0, 1.5]));
}

#[test]
fn a_piece_that_leads_to_no_pad_is_a_warning() {
    let mut scene = board();
    scene.pad(surface_pad(round(1.0)), [15.0, 15.0], Side::Front);
    // It joins the second piece with nothing but itself.
    scene.via([35.0, 15.0], "F.Cu", "B.Cu");
    let area = scene.area(&["F.Cu", "B.Cu"], &rectangle([10.0, 10.0], [60.0, 20.0])).clone();
    let without_net = {
        let area = scene.area(&["F.Cu"], &rectangle([10.0, 30.0], [60.0, 40.0]));
        let AreaKind::Copper { net, .. } = &mut area.kind else { panic!("it is a copper area") };
        *net = None;
        area.name = "Shield".into();
        area.clone()
    };
    let [left, middle, right] = [10.0, 30.0, 50.0].map(|x| region(&rectangle([x, 10.0], [x + 10.0, 20.0]), &[]));
    let [first, second] = [10.0, 30.0].map(|x| region(&rectangle([x, 30.0], [x + 10.0, 40.0]), &[]));
    let areas = vec![
        filled(&area, "F.Cu", vec![left, middle, right]),
        filled(&area, "B.Cu", vec![]),
        filled(&without_net, "F.Cu", vec![first, second]),
    ];
    let found = of_rule_with(&scene, areas.clone(), BoardRule::IsolatedCopper);
    let places: Vec<_> = found.iter().map(|problem| (problem.items[0], problem.at)).collect();
    let (own, other) = (BoardItem::Area(area.id), BoardItem::Area(without_net.id));
    assert_eq!(places, [(own, at(30.0, 10.0)), (own, at(50.0, 10.0)), (other, at(10.0, 30.0))]);
    assert_eq!(texts(&found)[1], "a piece of the copper area of SDA on F.Cu is connected to nothing");
    assert_eq!(texts(&found)[2], "a piece of the copper area Shield on F.Cu is connected to nothing");
    assert!(found.iter().all(|problem| problem.severity == Severity::Warning));

    let found = of_rule_with(&scene, areas, BoardRule::AreaNotFilled);
    assert_eq!(texts(&found), ["the copper area of SDA stays empty on B.Cu"]);
    assert_eq!((found[0].severity, found[0].at), (Severity::Warning, at(10.0, 10.0)));
}

#[test]
fn an_area_that_lost_all_its_copper_says_why() {
    let mut scene = board();
    let area = scene.area(&["F.Cu"], &rectangle([10.0, 10.0], [20.0, 20.0])).clone();
    let island = region(&rectangle([10.0, 10.0], [20.0, 20.0]), &[]);
    let lost = FilledArea { islands: vec![island], ..(*filled(&area, "F.Cu", vec![])).clone() };
    let found = of_rule_with(&scene, vec![Arc::new(lost)], BoardRule::AreaNotFilled);
    let expected = "the copper area of SDA stays empty on F.Cu, because nothing connects its copper there";
    assert_eq!(texts(&found), [expected]);
}

/// Around a pad of 1 x 1 mm at 10, 10 mm, with a gap of 0.5 mm.
const AROUND: [[f64; 2]; 4] = [[0.0, 0.0], [20.0, 0.0], [20.0, 20.0], [0.0, 20.0]];
const CLOSED: [[f64; 2]; 4] = [[9.0, 9.0], [11.0, 9.0], [11.0, 11.0], [9.0, 11.0]];
/// One spoke leads to the right.
const ONE_SPOKE: [[f64; 2]; 8] =
    [[9.0, 9.0], [11.0, 9.0], [11.0, 9.75], [10.0, 9.75], [10.0, 10.25], [11.0, 10.25], [11.0, 11.0], [9.0, 11.0]];
/// Below and above two spokes, to the left and to the right.
const BELOW: [[f64; 2]; 4] = [[9.0, 9.0], [11.0, 9.0], [11.0, 9.75], [9.0, 9.75]];
const ABOVE: [[f64; 2]; 4] = [[9.0, 10.25], [11.0, 10.25], [11.0, 11.0], [9.0, 11.0]];

fn pad_in_area(rules: PadRules) -> (Scene, Area) {
    let mut scene = board();
    let mut pad = surface_pad(PadShape::Rectangle { size: size(1.0, 1.0) });
    pad.rules = rules;
    scene.pad(pad, [10.0, 10.0], Side::Front);
    let area = scene.area(&["F.Cu"], &AROUND).clone();
    (scene, area)
}

/// Spokes to copper that nothing else is connected to do not count.
fn pad_in_connected_area() -> (Scene, Area) {
    let (mut scene, area) = pad_in_area(PadRules::default());
    scene.via([15.0, 15.0], "F.Cu", "B.Cu");
    (scene, area)
}

fn starved(scene: &Scene, area: &Area, pieces: Vec<Region>) -> Vec<String> {
    let found = of_rule_with(scene, vec![filled(area, "F.Cu", pieces)], BoardRule::StarvedThermal);
    let pad = BoardItem::Pad { owner: scene.footprints[0].owner, index: 0 };
    for problem in &found {
        assert_eq!((problem.severity, problem.at), (Severity::Error, at(10.0, 10.0)));
        assert_eq!(problem.items, [pad, BoardItem::Area(area.id)]);
    }
    found.into_iter().map(|problem| problem.text).collect()
}

#[test]
fn a_pad_needs_two_spokes() {
    let one = "pad 1 of X1 (SDA) has only 1 of at least 2 spokes to the copper area of SDA on F.Cu";
    let (scene, area) = pad_in_area(PadRules::default());
    assert_eq!(starved(&scene, &area, vec![region(&AROUND, &[&BELOW, &ABOVE])]), [""; 0]);
    assert_eq!(starved(&scene, &area, vec![region(&AROUND, &[&ONE_SPOKE])]), [one]);
    // That is an open connection, not a weak one.
    assert_eq!(starved(&scene, &area, vec![region(&AROUND, &[&CLOSED])]), [""; 0]);

    let (solid, area) = pad_in_area(PadRules { area: Some(AreaJoin::Solid), ..PadRules::default() });
    assert_eq!(starved(&solid, &area, vec![region(&AROUND, &[&ONE_SPOKE])]), [""; 0]);
    let (flat, area) = pad_in_area(PadRules { area: Some(AreaJoin::SpokesForHoles), ..PadRules::default() });
    assert_eq!(starved(&flat, &area, vec![region(&AROUND, &[&ONE_SPOKE])]), [""; 0], "it has no hole");
}

#[test]
fn the_board_says_how_many_spokes_a_pad_needs() {
    let (mut scene, area) = pad_in_area(PadRules::default());
    let mut with_least = |least: u8, holes: &[&[[f64; 2]]]| {
        scene.board.rules.minimum.spokes = least;
        starved(&scene, &area, vec![region(&AROUND, holes)])
    };
    assert_eq!(with_least(0, &[&ONE_SPOKE]), [""; 0]);
    assert_eq!(with_least(1, &[&ONE_SPOKE]), [""; 0]);
    let two = "pad 1 of X1 (SDA) has only 2 of at least 3 spokes to the copper area of SDA on F.Cu";
    assert_eq!(with_least(3, &[&BELOW, &ABOVE]), [two]);
    let [above_left, above_right] = [9.0, 10.25].map(|x| rectangle([x, 10.25], [x + 0.75, 11.0]));
    assert_eq!(with_least(3, &[&BELOW, &above_left, &above_right]), [""; 0]);
}

#[test]
fn a_track_into_the_area_counts_as_a_spoke() {
    let (mut scene, area) = pad_in_area(PadRules::default());
    // The spoke itself reaches under the pad.
    scene.track("F.Cu", [10.2, 10.0], [10.2, 10.7]);
    assert_eq!(starved(&scene, &area, vec![region(&AROUND, &[&ONE_SPOKE])]).len(), 1, "it hardly leaves the pad");
    scene.track("F.Cu", [10.0, 10.0], [10.0, 10.9]);
    assert_eq!(starved(&scene, &area, vec![region(&AROUND, &[&ONE_SPOKE])]).len(), 1, "it ends in the gap");
    scene.track("F.Cu", [10.0, 10.9], [10.0, 12.0]);
    assert_eq!(starved(&scene, &area, vec![region(&AROUND, &[&ONE_SPOKE])]).len(), 1, "it starts in the gap");
    scene.track("F.Cu", [10.0, 12.0], [10.0, 10.0]);
    assert_eq!(starved(&scene, &area, vec![region(&AROUND, &[&ONE_SPOKE])]).len(), 0);
    let closed = vec![region(&AROUND, &[&CLOSED])];
    assert_eq!(starved(&scene, &area, closed).len(), 0, "a pad without any spoke is joined by its track");
}

#[test]
fn a_track_above_the_area_counts_as_a_spoke() {
    let (mut scene, area) = pad_in_connected_area();
    let on_both = |scene: &mut Scene| {
        let mut through = pad(PadKind::Through, at(0.0, 0.0), PadShape::Rectangle { size: size(1.0, 1.0) }, &["*.Cu"]);
        through.hole = Some(size(0.5, 0.5));
        scene.footprints.clear();
        scene.pad(through, [10.0, 10.0], Side::Front);
    };
    let one_spoke = || vec![region(&AROUND, &[&ONE_SPOKE])];
    scene.track("B.Cu", [10.0, 10.0], [10.0, 12.0]);
    assert_eq!(starved(&scene, &area, one_spoke()).len(), 1, "the pad is not on the layer of the track");
    on_both(&mut scene);
    assert_eq!(starved(&scene, &area, one_spoke()).len(), 0);
}

#[test]
fn a_track_of_another_net_on_the_pad_counts_as_a_spoke() {
    let (mut scene, area) = pad_in_connected_area();
    scene.track_of("GND", "F.Cu", at(10.0, 10.7), at(10.0, 12.0));
    assert_eq!(starved(&scene, &area, vec![region(&AROUND, &[&ONE_SPOKE])]).len(), 1, "it does not touch the pad");
    scene.track_of("GND", "F.Cu", at(10.0, 10.4), at(10.0, 12.0));
    assert_eq!(starved(&scene, &area, vec![region(&AROUND, &[&ONE_SPOKE])]).len(), 0);
}

#[test]
fn a_via_in_the_pad_counts_as_a_spoke() {
    let (mut scene, area) = pad_in_area(PadRules::default());
    scene.via([10.2, 10.0], "F.Cu", "B.Cu");
    assert_eq!(starved(&scene, &area, vec![region(&AROUND, &[&ONE_SPOKE])]), [""; 0]);
}

#[test]
fn a_spoke_to_a_piece_without_a_way_on_does_not_count() {
    let (mut scene, area) = pad_in_area(PadRules::default());
    // The spokes to the left and to the right lead to two halves, which a slit through the pad's middle parts.
    let half = |x: f64| {
        let [near, far, middle] = [x, 2.0 * x, 0.05 * x].map(|x| 10.0 + x);
        let outline = [
            [middle, 0.0],
            [far, 0.0],
            [far, 20.0],
            [middle, 20.0],
            [middle, 11.0],
            [near, 11.0],
            [near, 10.25],
            [middle, 10.25],
            [middle, 9.75],
            [near, 9.75],
            [near, 9.0],
            [middle, 9.0],
        ];
        region(&outline, &[])
    };
    let halves = || vec![half(-1.0), half(1.0)];
    assert_eq!(starved(&scene, &area, halves()).len(), 0, "nothing else is connected to either of them");
    scene.pad(surface_pad(round(0.5)), [11.5, 5.0], Side::Front);
    assert_eq!(starved(&scene, &area, halves()).len(), 1, "only the right one leads on");
    scene.pad(surface_pad(round(0.5)), [8.5, 5.0], Side::Front);
    assert_eq!(starved(&scene, &area, halves()).len(), 0, "both lead on");
}

#[test]
fn a_spoke_without_a_way_on_does_not_help_a_track() {
    let (mut scene, area) = pad_in_area(PadRules::default());
    let left = region(
        &[[0.0, 0.0], [9.0, 0.0], [9.0, 9.75], [10.0, 9.75], [10.0, 10.25], [9.0, 10.25], [9.0, 20.0], [0.0, 20.0]],
        &[],
    );
    let right = region(&rectangle([12.0, 0.0], [20.0, 20.0]), &[]);
    scene.track("F.Cu", [10.3, 10.3], [13.0, 10.3]);
    assert_eq!(starved(&scene, &area, vec![left.clone(), right.clone()]).len(), 1, "only the track leads on");
    scene.pad(surface_pad(round(0.5)), [5.0, 5.0], Side::Front);
    assert_eq!(starved(&scene, &area, vec![left, right]).len(), 0, "the spoke does as well");
}

#[test]
fn a_component_without_a_place_has_no_spokes() {
    let (mut scene, area) = pad_in_area(PadRules::default());
    last_footprint(&mut scene).is_placed = false;
    assert_eq!(starved(&scene, &area, vec![region(&AROUND, &[&ONE_SPOKE])]), [""; 0]);
    assert_eq!(area.kind.net(), Some(&NetName::new(NET)));
}
