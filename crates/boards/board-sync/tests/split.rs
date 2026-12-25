mod common;

use std::{collections::BTreeMap, sync::Arc};

use allsmith_board_sync::follow_with_copper;
use allsmith_copper_geometry::testing::{NET, mm};
use allsmith_electronics_model::{AreaKind, BoardEdit, CopperIds, LoosePad, NetName, Pad, Shape};
use allsmith_electronics_state::BoardItem;

use common::*;

fn rename(from: &str, to: &str) -> BoardEdit {
    BoardEdit::RenameNets { names: [(from.into(), to.into())].into() }
}

fn split(net: &str, into: &str, is_new: bool, copper: CopperIds) -> BoardEdit {
    BoardEdit::SplitNet { net: net.into(), into: into.into(), is_new, copper }
}

fn tracks(items: &[BoardItem]) -> CopperIds {
    let ids = items.iter().map(|item| if let BoardItem::Track(id) = item { *id } else { panic!("{item} is no track") });
    let mut tracks: Vec<_> = ids.collect();
    tracks.sort_unstable();
    CopperIds { tracks, ..CopperIds::default() }
}

/// `a` and `b` are joined by a track, `c` and `d` as well. `e` has no copper, and one track touches no pad.
fn two_groups() -> (Bench, [BoardItem; 3]) {
    let places = [('a', [0.0, 0.0]), ('b', [10.0, 0.0]), ('c', [0.0, 10.0]), ('d', [10.0, 10.0]), ('e', [20.0, 0.0])];
    let mut bench = Bench::new(&places);
    let tracks = [
        bench.track([0.0, 0.0], [10.0, 0.0]),
        bench.track([0.0, 10.0], [10.0, 10.0]),
        bench.track([0.0, 20.0], [10.0, 20.0]),
    ];
    (bench, tracks)
}

#[test]
fn t_sync_02_each_group_of_copper_goes_to_the_net_of_its_pads() {
    let (bench, tracks) = two_groups();
    let whole = vec![(NET, "abcde")];
    let cases = [
        ("the smaller half is new", whole.clone(), vec![(NET, "abe"), ("SCL", "cd")], [NET, "SCL", NET]),
        ("the smaller half keeps the name", whole.clone(), vec![(NET, "cd"), ("SCL", "abe")], ["SCL", NET, "SCL"]),
        ("three parts", whole.clone(), vec![("X", "e"), ("SCL", "cd"), (NET, "ab")], [NET, "SCL", NET]),
        ("both halves are new", whole.clone(), vec![("X", "ab"), ("Y", "cde")], ["X", "Y", "Y"]),
        ("two new halves with as many pins", whole.clone(), vec![("X", "cd"), ("Y", "ab")], ["Y", "X", "Y"]),
        ("a half joins another net", vec![(NET, "abcd"), ("O", "e")], vec![(NET, "ab"), ("O", "cde")], [NET, "O", NET]),
        ("a group that no net has a pin of", whole.clone(), vec![(NET, "ab"), ("SCL", "e")], [NET; 3]),
        ("no pin has a net", whole, vec![], [NET, NET, NET]),
    ];
    for (name, before, after, expected) in cases {
        assert_eq!(bench.nets(&before, &after, &tracks), expected, "{name}");
    }
}

#[test]
fn t_sync_02_a_group_of_copper_reaches_through_vias_areas_and_loose_footprints() {
    let mut bench = Bench::new(&[('a', [0.0, 0.0]), ('b', [10.0, 0.0])]);
    let front = bench.track([10.0, 0.0], [12.0, 0.0]);
    let via = bench.scene.via([12.0, 0.0], "F.Cu", "B.Cu");
    let back = bench.scene.track("B.Cu", [12.0, 0.0], [14.0, 0.0]);
    let area = bench.area(&["B.Cu"], &[[[13.0, -1.0], [16.0, 1.0]]]);
    let far_via = bench.scene.via([15.0, 0.0], "F.Cu", "B.Cu");
    let pads = [("1", 0.0), ("2", 0.8), ("3", 5.0)];
    let pads = pads.map(|(number, x)| Pad { number: number.into(), at: mm(x, 0.0), ..small_pad() });
    let loose = bench.loose(pads.into(), [15.0, 0.0]);
    let line = Shape::Lines { points: vec![mm(16.0, 0.0), mm(17.0, 5.0)] };
    let drawing = bench.scene.drawing("F.Cu", line, 0.2, false);
    let left = bench.track([0.0, 0.0], [5.0, 0.0]);

    let board = edited(&bench.scene.board, &bench.edits(&[(NET, "ab")], &[(NET, "a"), ("SCL", "b")]));
    for item in [front, via, back, area, far_via, drawing] {
        assert_eq!(net_of(&board, item), "SCL", "{item}");
    }
    assert_eq!(net_of(&board, left), NET);
    let pads = &board.loose.iter().find(|footprint| footprint.id == loose).unwrap().pads;
    let expected = [("1", "SCL"), ("2", "SCL"), ("3", NET)].map(|(number, net)| (number.to_owned(), net.into()));
    assert_eq!(*pads, BTreeMap::from(expected), "pad 3 touches nothing");
}

#[test]
fn t_sync_02_an_area_in_several_pieces_and_pads_with_one_number_count_as_one_thing() {
    let places = [('a', 0.0), ('b', 10.0), ('c', 20.0), ('d', 30.0), ('e', 40.0)].map(|(letter, x)| (letter, [x, 0.0]));
    let around_a = [[-1.0, -1.0], [1.0, 1.0]];
    let around_b_and_c = [[9.0, -1.0], [21.0, 1.0]];
    let cases = [
        ("most of its pads stay", [(NET, "bcde"), ("SCL", "a")], [NET, "SCL", NET]),
        ("most of its pads go", [(NET, "ade"), ("SCL", "bc")], ["SCL", NET, "SCL"]),
    ];
    for (name, after, expected) in cases {
        let mut bench = Bench::new(&places);
        let area = bench.area(&["F.Cu", "B.Cu"], &[around_a, around_b_and_c]);
        let items = [area, bench.track([0.0, 0.0], [0.0, 5.0]), bench.track([10.0, 0.0], [10.0, 5.0])];
        assert_eq!(bench.nets(&[(NET, "abcde")], &after, &items), expected, "{name}");

        let mut bench = Bench::new(&places);
        bench.track([10.0, 0.0], [20.0, 0.0]);
        let pads = [mm(0.0, 0.0), mm(10.0, 0.0)].map(|at| Pad { at, ..small_pad() });
        bench.loose(pads.into(), [0.0, 0.0]);
        let board = edited(&bench.scene.board, &bench.edits(&[(NET, "abcde")], &after));
        assert_eq!(board.loose[0].pads["1"], NetName::new(expected[0]), "{name}");
    }
}

/// `edits` gets the track between `c` and `d`.
struct ClassCase {
    name: &'static str,
    before: &'static [(&'static str, &'static str)],
    after: &'static [(&'static str, &'static str)],
    edits: fn(CopperIds) -> Vec<BoardEdit>,
    class: &'static [&'static str],
}

#[test]
fn t_sync_02_a_new_net_starts_with_the_class_of_the_old_one() {
    let cases = [
        ClassCase {
            name: "new",
            before: &[(NET, "abcde")],
            after: &[(NET, "abe"), ("SCL", "cd")],
            edits: |lower| vec![split(NET, "SCL", true, lower)],
            class: &[NET, "SCL"],
        },
        ClassCase {
            name: "new and without copper",
            before: &[(NET, "abcde")],
            after: &[(NET, "abcd"), ("SCL", "e")],
            edits: |_| vec![split(NET, "SCL", true, CopperIds::default())],
            class: &[NET, "SCL"],
        },
        ClassCase {
            name: "two new ones, the larger first",
            before: &[(NET, "abcde")],
            after: &[("A", "e"), (NET, "ab"), ("SCL", "cd")],
            edits: |lower| vec![split(NET, "SCL", true, lower), split(NET, "A", true, CopperIds::default())],
            class: &[NET, "SCL", "A"],
        },
        ClassCase {
            name: "known from before",
            before: &[(NET, "abcd"), ("SCL", "e")],
            after: &[(NET, "ab"), ("SCL", "cde")],
            edits: |lower| vec![split(NET, "SCL", false, lower)],
            class: &[NET],
        },
        ClassCase {
            name: "known from before and without copper",
            before: &[(NET, "abcd"), ("SCL", "e")],
            after: &[(NET, "abc"), ("SCL", "de")],
            edits: |_| vec![],
            class: &[NET],
        },
        ClassCase {
            name: "the old name goes to the smaller half",
            before: &[(NET, "abcde")],
            after: &[("SCL", "abe"), (NET, "cd")],
            edits: |lower| vec![rename(NET, "SCL"), split("SCL", NET, true, lower)],
            class: &["SCL", NET],
        },
    ];
    for ClassCase { name, before, after, edits, class } in cases {
        let (mut bench, [_, lower, _]) = two_groups();
        bench.scene.class(0.5, &[NET]);
        let found = bench.edits(before, after);
        assert_eq!(found, edits(tracks(&[lower])), "{name}");
        let nets = edited(&bench.scene.board, &found).rules.classes.swap_remove(0).nets;
        assert_eq!(nets, class.iter().map(|net| NetName::new(net)).collect::<Vec<_>>(), "{name}");
    }
}

#[test]
fn only_what_is_needed_is_changed_and_looked_at() {
    let (bench, _) = two_groups();
    assert_eq!(bench.edits(&[(NET, "abcde")], &[(NET, "abcd"), ("SCL", "e")]), []);
    let (before, after) = (bench.netlist(&[(NET, "abcde")]), bench.netlist(&[("SCL", "abcde")]));
    let edits = follow_with_copper(&bench.scene.board, &before, &after, || panic!("no net was split"));
    assert_eq!(edits, [rename(NET, "SCL")]);
}

#[test]
fn t_sync_03_copper_between_two_nets_stays_whole() {
    let places = [('a', 0.0), ('b', 10.0), ('c', 20.0), ('d', 30.0), ('e', 40.0)].map(|(letter, x)| (letter, [x, 0.0]));
    let mut bench = Bench::new(&places);
    let joined = [bench.track([0.0, 0.0], [10.0, 0.0]), bench.track([10.0, 0.0], [20.0, 0.0])];
    let cases = [
        ("most of its pads go", vec![(NET, "ade"), ("SCL", "bc")], "SCL"),
        ("most of its pads stay", vec![(NET, "abde"), ("SCL", "c")], NET),
        ("as many go as stay, and one component is deleted", vec![(NET, "ade"), ("SCL", "b")], NET),
        ("the component at one end is deleted", vec![(NET, "bcde")], NET),
        ("all components at it are deleted", vec![(NET, "de")], NET),
    ];
    for (name, after, expected) in cases {
        assert_eq!(bench.nets(&[(NET, "abcde")], &after, &joined), [expected; 2], "{name}");
    }
}

#[test]
fn what_the_same_change_takes_away_or_gives_another_net_is_left_alone() {
    let mut bench = Bench::new(&[('a', [0.0, 0.0]), ('b', [10.0, 0.0])]);
    let around_b = [[9.0, -1.0], [11.0, 1.0]];
    let areas = [(); 3].map(|()| bench.area(&["F.Cu"], &[around_b]));
    let tracks = [(); 2].map(|()| bench.track([10.0, 0.0], [10.0, 5.0]));
    let loose = [(); 2].map(|()| bench.loose(vec![small_pad()], [10.0, 0.0]));
    let earlier = bench.state();

    let board = &mut bench.scene.board;
    board.areas.remove(0);
    let AreaKind::Copper { net, .. } = &mut Arc::make_mut(&mut board.areas[0]).kind else { panic!("it is of copper") };
    *net = Some("GND".into());
    board.tracks.remove(0);
    board.loose.remove(0);

    let (before, after) = (bench.netlist(&[(NET, "ab")]), bench.netlist(&[(NET, "a"), ("SCL", "b")]));
    let edits = follow_with_copper(&bench.scene.board, &before, &after, || earlier);
    let (BoardItem::Area(area), BoardItem::Track(track)) = (areas[2], tracks[1]) else {
        panic!("they are what they are")
    };
    let pads = vec![LoosePad { footprint: loose[1], number: "1".into() }];
    let copper = CopperIds { tracks: vec![track], areas: vec![area], pads, ..CopperIds::default() };
    assert_eq!(edits, [split(NET, "SCL", true, copper)]);
}
