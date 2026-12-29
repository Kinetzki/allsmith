//! Copper of filled areas, which is part of the nets as tracks are.

use std::{collections::BTreeSet, sync::Arc};

use allsmith_copper_geometry::{
    Copper, Piece, RegionMap,
    testing::{NET, Scene, mm, points, rectangle, round, surface_pad},
};
use allsmith_electronics_model::{AreaId, Bounds, CopperLayer, Point, Region, Side};
use allsmith_electronics_state::{BoardItem, FilledArea};

/// Clockwise corners become a hole, as in a real one.
fn region(outline: &[[f64; 2]], holes: &[&[[f64; 2]]]) -> Region {
    let clockwise = |corners: &&[[f64; 2]]| points(corners).into_iter().rev().collect();
    Region { outline: points(outline), holes: holes.iter().map(clockwise).collect() }
}

fn filled(layer: CopperLayer, pieces: Vec<Region>) -> Arc<FilledArea> {
    Arc::new(FilledArea { area: AreaId::new(), layer, net: Some(NET.into()), pieces, islands: Vec::new(), mark: 0 })
}

/// What belongs together: the shapes by their item, and the pieces.
fn groups(copper: &Copper) -> BTreeSet<(BTreeSet<BoardItem>, Vec<Piece>)> {
    let groups = copper.groups(&NET.into()).into_iter();
    groups
        .map(|group| (group.shapes.iter().map(|&shape| copper.shapes()[shape].item).collect(), group.pieces))
        .collect()
}

fn piece(area: usize, piece: usize) -> Piece {
    Piece { area, piece }
}

#[test]
fn t_copper_03_areas_join_what_they_touch() {
    let mut scene = Scene::new(2);
    let inside = scene.track("F.Cu", [2.0, 2.0], [3.0, 2.0]);
    let at_the_edge = scene.track("F.Cu", [10.1, 5.0], [15.0, 5.0]);
    let in_the_hole = scene.pad(surface_pad(round(1.0)), [5.0, 5.0], Side::Front);
    let on_the_back = scene.track("B.Cu", [2.0, 2.0], [3.0, 2.0]);
    let via = scene.via([1.0, 1.0], "F.Cu", "B.Cu");
    let front = region(&rectangle([0.0, 0.0], [10.0, 10.0]), &[&rectangle([4.0, 4.0], [6.0, 6.0])]);
    let apart = region(&rectangle([20.0, 0.0], [21.0, 1.0]), &[]);
    let back = region(&rectangle([0.0, 0.0], [1.5, 1.5]), &[]);
    let areas = [filled(CopperLayer::FRONT, vec![front, apart]), filled(CopperLayer::BACK, vec![back])];
    let copper = scene.copper().with_areas(&areas);
    let expected = [
        ([inside, at_the_edge, via].into(), vec![piece(0, 0), piece(1, 0)]),
        ([].into(), vec![piece(0, 1)]),
        ([in_the_hole].into(), vec![]),
        ([on_the_back].into(), vec![]),
    ];
    assert_eq!(groups(&copper), BTreeSet::from(expected));
    assert_eq!(scene.copper().with_areas(&areas).with_areas(&[]).groups(&NET.into()).len(), 5, "without the areas");
}

#[test]
fn a_changed_board_takes_over_the_areas_of_the_earlier_one() {
    let mut scene = Scene::new(2);
    scene.track("F.Cu", [2.0, 2.0], [3.0, 2.0]);
    let whole = region(&rectangle([0.0, 0.0], [10.0, 10.0]), &[]);
    let front = filled(CopperLayer::FRONT, vec![whole]);
    let earlier = scene.copper().with_areas(&[Arc::clone(&front)]);
    scene.track("F.Cu", [9.0, 9.0], [12.0, 9.0]);
    let later = scene.copper().with_areas_of(&earlier);
    assert_eq!(groups(&later), groups(&scene.copper().with_areas(&[Arc::clone(&front)])));
    assert_eq!(groups(&later).len(), 1);

    let back = filled(CopperLayer::BACK, vec![region(&rectangle([0.0, 0.0], [1.0, 1.0]), &[])]);
    let both = [back, front];
    assert_eq!(groups(&later.with_areas(&both)), groups(&scene.copper().with_areas(&both)));
}

#[test]
fn t_copper_03_areas_that_touch_belong_together() {
    let square = |left: f64, right: f64| region(&rectangle([left, left], [right, right]), &[]);
    let cases = [
        ("side by side", square(0.0, 10.0), region(&rectangle([10.0, 2.0], [12.0, 4.0]), &[]), true),
        ("overlapping", square(0.0, 10.0), square(8.0, 12.0), true),
        ("one within the other", square(0.0, 10.0), square(4.0, 5.0), true),
        ("crossing", square(0.0, 10.0), region(&rectangle([4.0, -5.0], [5.0, 15.0]), &[]), true),
        ("a micrometre apart", square(0.0, 10.0), region(&rectangle([10.001, 0.0], [12.0, 4.0]), &[]), false),
        (
            "one in the hole of the other",
            region(&rectangle([0.0, 0.0], [10.0, 10.0]), &[&rectangle([2.0, 2.0], [8.0, 8.0])]),
            square(4.0, 5.0),
            false,
        ),
    ];
    for (name, a, b, is_one) in cases {
        for (order, pair) in [("a, b", [a.clone(), b.clone()]), ("b, a", [b, a])] {
            let areas = pair.map(|region| filled(CopperLayer::FRONT, vec![region]));
            let copper = Scene::new(2).copper().with_areas(&areas);
            assert_eq!(copper.groups(&NET.into()).len(), if is_one { 1 } else { 2 }, "{name} ({order})");
        }
    }
}

#[test]
fn t_copper_04_open_connections_lead_to_the_edge_of_an_area() {
    let mut scene = Scene::new(2);
    let pad = scene.pad(surface_pad(round(1.0)), [13.0, 5.0], Side::Front);
    scene.pad(surface_pad(round(1.0)), [5.0, 5.0], Side::Front);
    // Nothing connects the second one, and it was kept on purpose. No line leads there.
    let pieces = [[0.0, 10.0], [20.0, 21.0]].map(|[left, right]| region(&rectangle([left, 0.0], [right, 10.0]), &[]));
    let area = filled(CopperLayer::FRONT, pieces.into());
    let copper = scene.copper().with_areas(&[Arc::clone(&area)]);
    let open = copper.open_connections();
    let [open] = open.as_slice() else { panic!("one is missing: {open:?}") };
    let mut ends = [(open.from, open.items[0]), (open.to, open.items[1])];
    ends.sort_by_key(|(_, item)| *item == BoardItem::Area(area.area));
    assert_eq!(ends[0], (mm(13.0, 5.0), pad));
    let (at, item) = ends[1];
    assert_eq!(item, BoardItem::Area(area.area));
    assert_eq!(at.x, mm(10.0, 0.0).x);
    assert!((at.y - mm(0.0, 5.0).y).abs() <= 500_000, "within half a millimetre of the nearest place: {at:?}");
}

#[test]
fn a_map_finds_regions_as_quickly_as_it_finds_nothing() {
    let steps: Vec<Region> =
        (0..100).map(f64::from).map(|n| region(&rectangle([n, n], [n + 0.9, n + 0.9]), &[])).collect();
    let map = RegionMap::new(&steps);
    for (n, step) in steps.iter().enumerate() {
        let middle = step.outline[0] + Point::um(450, 450);
        assert_eq!(map.at(middle), Some(n));
        assert_eq!(map.at(middle + Point::um(500, 500)), None, "between two of them");
        assert_eq!(map.touched_by(&[middle], 0), [n]);
        let line = [middle, middle + Point::um(2_000, 2_000)];
        let all: Vec<_> = (n..100.min(n + 3)).collect();
        assert_eq!(map.touched_by(&line, 0), all, "a line across three of them");
        assert!(map.touched_by(&[middle + Point::um(1_000, 0)], 540_000).is_empty(), "just too far away");
        assert_eq!(map.touched_by(&[middle + Point::um(1_000, 0)], 550_000).first(), Some(&n));
    }
    let empty = RegionMap::new(&[]);
    assert_eq!((empty.at(Point::ORIGIN), empty.touched_by(&[Point::ORIGIN], 1_000)), (None, vec![]));
}

#[test]
fn a_map_finds_the_edges_within_some_bounds() {
    let columns = (0..100).map(f64::from).map(|n| region(&rectangle([n, 0.0], [n + 0.9, 50.0]), &[]));
    let map = RegionMap::new(&columns.collect::<Vec<_>>());
    let within = |from: Point, to: Point| {
        let edges = map.edges_within(Bounds { min: from, max: to }).map(|[a, b]| (a.min(b), a.max(b)));
        edges.collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>()
    };
    let upright = |x: f64| (mm(x, 0.0), mm(x, 50.0));
    assert_eq!(within(mm(7.8, 20.0), mm(8.1, 20.1)), [upright(7.9), upright(8.0)]);
    assert_eq!(within(mm(7.9, 20.0), mm(7.95, 20.1)), [upright(7.9)], "one that only touches them");
    assert_eq!(within(mm(7.2, 20.0), mm(7.8, 20.1)), [], "in the middle of one");
    assert_eq!(within(mm(7.2, -5.0), mm(7.8, 0.1)), [(mm(7.0, 0.0), mm(7.9, 0.0))]);
    assert_eq!(RegionMap::new(&[]).edges_within(Bounds { min: mm(0.0, 0.0), max: mm(1.0, 1.0) }).count(), 0);
}
