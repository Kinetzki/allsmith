use std::collections::BTreeSet;

use allsmith_electronics_model::{Pad, PadKind, PadShape, Point, Side};
use allsmith_electronics_state::{BoardItem, OpenConnection, PlacedFootprint};

use allsmith_copper_geometry::testing::{NET, Scene, footprint, mm, pad, placed, round, size};

fn surface(shape: PadShape) -> Pad {
    pad(PadKind::Surface, Point::ORIGIN, shape, &["F.Cu", "F.Paste", "F.Mask"])
}

fn length(connections: &[OpenConnection]) -> f64 {
    connections.iter().map(|open| open.from.distance(open.to)).sum()
}

/// Rows of round pads, 2 mm apart from left to right and 3 mm from row to row.
fn grid(columns: u32, rows: u32) -> Scene {
    let mut scene = Scene::new(2);
    for column in 0..columns {
        for row in 0..rows {
            let at = [2.0 * f64::from(column), 3.0 * f64::from(row)];
            scene.pad(surface(round(1.0)), at, Side::Front);
        }
    }
    scene
}

#[test]
fn t_copper_04_one_line_less_than_groups() {
    // In a grid the shortest lines join every row, and the rows once each.
    for (columns, rows, lines, millimetres) in [(1, 1, 0, 0.0), (2, 1, 1, 2.0), (8, 5, 39, 7.0 * 5.0 * 2.0 + 4.0 * 3.0)]
    {
        let mut scene = grid(columns, rows);
        let open = scene.copper().open_connections();
        assert_eq!(open.len(), lines, "{columns} x {rows}");
        assert_eq!(length(&open), millimetres * 1e6, "{columns} x {rows}");
        for OpenConnection { net, from, to, .. } in open {
            scene.track_of(net.as_str(), "F.Cu", from, to);
        }
        assert_eq!(scene.copper().open_connections(), [], "{columns} x {rows}: the lines close the net");
    }
}

/// Joins the nearest pair of places that is still apart, until none is left. Slow, but plainly right.
fn shortest(groups: &[Vec<Point>]) -> f64 {
    let mut pairs = Vec::new();
    for (a, own) in groups.iter().enumerate() {
        for (b, others) in groups.iter().enumerate().skip(a + 1) {
            let lengths = own.iter().flat_map(|from| others.iter().map(|to| from.distance(*to)));
            pairs.push((lengths.fold(f64::INFINITY, f64::min), a, b));
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut names: Vec<_> = (0..groups.len()).collect();
    let mut total = 0.0;
    for (length, a, b) in pairs {
        let (kept, dropped) = (names[a], names[b]);
        if kept != dropped {
            total += length;
            names.iter_mut().filter(|name| **name == dropped).for_each(|name| *name = kept);
        }
    }
    total
}

#[test]
fn t_copper_04_the_lines_are_as_short_as_possible() {
    let mut scene = Scene::new(2);
    let mut groups = Vec::new();
    for step in 0..40 {
        // Neither regular nor random: every track lies elsewhere, and no two of them touch.
        let (column, row) = (f64::from(step % 8), f64::from(step / 8));
        let shift = f64::from(step * step * 7 % 11) / 10.0;
        let (from, to) = ([column * 5.0 + shift, row * 4.0 + shift], [column * 5.0 + 3.0, row * 4.0 + 2.0 * shift]);
        scene.track("F.Cu", from, to);
        groups.push(vec![mm(from[0], from[1]), mm(to[0], to[1])]);
    }
    let open = scene.copper().open_connections();
    assert_eq!(open.len(), 39);
    let (found, expected) = (length(&open), shortest(&groups));
    assert!((found - expected).abs() < 1.0, "{found} nm instead of {expected}");
}

#[test]
fn t_copper_04_lines_end_at_pads_tracks_and_vias() {
    let mut scene = Scene::new(2);
    let rectangle = PadShape::Rectangle { size: size(3.0, 1.0) };
    let hole = Pad { offset: mm(1.0, 0.0), ..pad(PadKind::Through, Point::ORIGIN, rectangle, &["*.Cu", "*.Mask"]) };
    let pad = scene.pad(hole, [0.0, 0.0], Side::Front);
    scene.track("F.Cu", [2.3, 0.3], [2.3, 4.0]);
    let near = scene.track("B.Cu", [2.3, 5.0], [2.3, 9.0]);
    let via = scene.via([8.3, 9.0], "F.Cu", "B.Cu");
    let open = scene.copper().open_connections();
    let track = BoardItem::Track(scene.board.tracks[0].id);
    let net = || NET.into();
    assert_eq!(
        open,
        [
            OpenConnection { net: net(), from: mm(2.3, 4.0), to: mm(2.3, 5.0), items: [track, near] },
            OpenConnection { net: net(), from: mm(2.3, 9.0), to: mm(8.3, 9.0), items: [near, via] },
        ]
    );
    scene.board.tracks.clear();
    // The middle of the pad's copper is 1 mm beside that of its hole.
    let open = scene.copper().open_connections();
    assert_eq!(open, [OpenConnection { net: net(), from: mm(1.0, 0.0), to: mm(8.3, 9.0), items: [pad, via] }]);
}

#[test]
fn t_copper_04_a_pad_is_named_where_a_track_ends_in_its_middle() {
    let mut scene = Scene::new(2);
    let left = scene.pad(surface(round(1.0)), [0.0, 0.0], Side::Front);
    let right = scene.pad(surface(round(1.0)), [9.0, 0.0], Side::Front);
    scene.track("F.Cu", [0.0, 0.0], [-5.0, 0.0]);
    scene.track("F.Cu", [9.0, 0.0], [14.0, 0.0]);
    let open = scene.copper().open_connections();
    assert_eq!(open.len(), 1);
    assert_eq!((open[0].from, open[0].to, open[0].items), (mm(0.0, 0.0), mm(9.0, 0.0), [left, right]));
}

#[test]
fn t_copper_04_every_net_for_itself_and_sorted() {
    let mut scene = Scene::new(2);
    for (y, net) in [(0.0, "SDA"), (1.0, "+3V3"), (2.0, "GND"), (3.0, "+3V3")] {
        for x in [0.0, 5.0] {
            scene.track_of(net, "F.Cu", mm(x, y), mm(x + 1.0, y));
        }
    }
    let first = scene.copper().open_connections();
    let nets: Vec<_> = first.iter().map(|open| open.net.as_str()).collect();
    assert_eq!(nets, ["+3V3", "+3V3", "+3V3", "GND", "SDA"]);
    assert_eq!(scene.copper().open_connections(), first);
}

#[test]
fn t_copper_04_components_without_a_place_are_connected_too() {
    let mut scene = Scene::new(2);
    let on_board = scene.pad(surface(round(1.0)), [0.0, 0.0], Side::Front);
    let beside = placed(footprint(vec![surface(round(1.0))]), mm(-20.0, 0.0), 0, Side::Front);
    let beside = scene.footprint(PlacedFootprint { is_placed: false, ..beside });
    let open = scene.copper().open_connections();
    assert_eq!(open.len(), 1);
    assert_eq!(BTreeSet::from(open[0].items), BTreeSet::from([on_board, beside[0]]));
}

#[test]
fn a_lifted_component_leaves_its_tracks_behind() {
    let mut scene = Scene::new(2);
    scene.pad(surface(round(1.0)), [0.0, 0.0], Side::Front);
    let two = placed(footprint(vec![surface(round(1.0)), surface(round(1.0))]), mm(9.0, 0.0), 0, Side::Front);
    let lifted = scene.footprint(two);
    let track = scene.track("F.Cu", [0.0, 0.0], [9.0, 0.0]);
    let copper = scene.copper();
    assert_eq!(copper.open_connections(), []);

    let open = copper.open_connections_apart(|item| lifted.contains(&item));
    let [open] = &open[..] else { panic!("its two pads still touch each other: {open:?}") };
    assert_eq!((open.from, open.to), (mm(9.0, 0.0), mm(9.0, 0.0)));
    assert_eq!(BTreeSet::from(open.items), BTreeSet::from([track, lifted[0]]));
}

#[test]
fn a_line_begins_at_the_track_that_stays_and_not_at_the_pad_that_is_lifted() {
    let mut scene = Scene::new(2);
    let lifted = scene.pad(surface(round(1.0)), [0.0, 0.0], Side::Front);
    let track = scene.track("F.Cu", [0.0, 0.0], [0.0, 5.0]);
    let far = scene.pad(surface(round(1.0)), [9.0, 0.0], Side::Front);
    let copper = scene.copper();
    let items = |open: &[OpenConnection]| open.iter().map(|open| BTreeSet::from(open.items)).collect::<Vec<_>>();
    assert_eq!(items(&copper.open_connections()), [BTreeSet::from([lifted, far])]);
    let open = copper.open_connections_apart(|item| item == lifted);
    assert_eq!(items(&open), [BTreeSet::from([lifted, track]), BTreeSet::from([track, far])]);
}

#[test]
fn a_net_with_two_thousand_pads() {
    let open = grid(50, 40).copper().open_connections();
    assert_eq!(open.len(), 1_999);
    assert_eq!(length(&open), (49.0 * 40.0 * 2.0 + 39.0 * 3.0) * 1e6);
}
