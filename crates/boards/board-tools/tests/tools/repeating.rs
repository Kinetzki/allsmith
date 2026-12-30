//! T-BTOOL-14: a finished channel is repeated for others that are wired in the same way.

use std::collections::BTreeSet;

use allsmith_board_tools::{BoardTool, Outcome};
use allsmith_copper_geometry::testing::{long, mm, rectangle};
use allsmith_electronics_model::{
    Angle, BoardEdit, CopperLayer, NetName, Point, Side, TextPlace, TextStyle, Track, TrackId,
};
use allsmith_electronics_state::BoardRule;

use crate::{
    bench::{Bench, Settled, found, names, sentences},
    motors::{CHANNELS, Change, DRIVERS, INPUT, PROCESSOR, TRACKS, VIAS, area, change, in_first, motors},
};

const ALL: &[&str] = &CHANNELS[0];

fn repeat(components: &[&str], to: &[&str]) -> BoardTool {
    BoardTool::RepeatChannel { components: names(components), to: names(to) }
}

/// Whatever lies around a driver as seen from it, without the number of its channel.
fn around(board: &Settled, driver: &str) -> BTreeSet<String> {
    let driver = found(&board.state, driver);
    let is_behind = driver.side == Side::Back;
    let frame = driver.frame();
    let seen = |points: &[Point]| {
        let seen: BTreeSet<_> = points.iter().map(|point| frame.own_point(*point)).collect();
        let is_near = |[x, y]: [f64; 2]| (-7.0..19.3).contains(&x) && (-7.7..4.6).contains(&y);
        seen.iter().all(|point| is_near(<[f64; 2]>::from(*point))).then_some(seen)
    };
    let of = |net: &Option<NetName>| net.as_ref().map(|net| net.as_str().trim_end_matches(char::is_numeric).to_owned());
    let layer = |layer: CopperLayer| if is_behind { layer.flipped(2) } else { layer };

    let components = board.state.footprints.iter().filter_map(|placed| {
        let place = [placed.at, placed.frame().point(mm(1.0, 0.0))].map(|point| seen(&[point]));
        let name = placed.reference_place;
        place[0].is_some().then(|| format!("{} {place:?} {} {name:?}", placed.value, placed.side == driver.side))
    });
    let tracks = board.tracks().iter().filter_map(|track| {
        let ends = seen(&[track.from, track.to])?;
        Some(format!("{:?} {} {:?} {ends:?}", of(&track.net), layer(track.layer), track.width))
    });
    let vias = board.vias().iter().filter_map(|via| Some(format!("{:?} {:?}", of(&via.net), seen(&[via.at])?)));
    let areas = board.state.board.areas.iter().filter_map(|area| {
        let layers = if is_behind { area.layers.flipped(2) } else { area.layers };
        Some(format!("{:?} {layers:?} {:?}", of(&area.kind.net().cloned()), seen(&area.outline)?))
    });
    components.chain(tracks).chain(vias).chain(areas).collect()
}

fn remarks(outcome: &Outcome) -> [Vec<String>; 3] {
    [&outcome.left_out, &outcome.to_check, &outcome.not_judged].map(|remarks| sentences(remarks))
}

/// What a component of the first channel has as its place in the second one.
fn in_second([x, y]: [f64; 2]) -> Point {
    let ([left, up], ..) = DRIVERS[1];
    mm(left - y, up + x)
}

#[test]
fn t_btool_14_every_channel_gets_the_same_layout() {
    let mut bench = motors();
    let name = TextPlace { at: mm(0.0, 2.5), angle: Angle::ZERO, style: TextStyle::BOARD, hidden: false };
    change(&mut bench, "Q5").reference_place = Some(name);
    let before = bench.settled();
    let (after, outcome) = before.used(&repeat(ALL, &[]));
    let copper = format!("{} tracks, {} vias and 3 areas were added", 3 * TRACKS, 3 * VIAS.len());
    assert_eq!(outcome.summary, ["U2, U3 and U4 are laid out like U5", "33 components were moved", &copper]);
    assert_eq!(remarks(&outcome), <[Vec<String>; 3]>::default());

    let finished = around(&after, "U5");
    assert_eq!((finished.len(), &around(&before, "U5")), (12 + TRACKS + VIAS.len() + 1, &finished));
    // Turned by 90° and by 180°, and on the back.
    for driver in ["U4", "U3", "U2"] {
        assert_eq!(around(&after, driver), finished, "{driver}");
    }
    let stays = |reference: &&str| found(&after.state, reference) == found(&before.state, reference);
    assert!(["U2", "U3", "U4", PROCESSOR, INPUT].iter().all(stays));
    // What leads to the processor and to the supply is still to be laid.
    assert_eq!(after.broken_rules(), [BoardRule::UnconnectedItems; 6]);

    let (_, again) = after.used(&repeat(ALL, &[]));
    assert_eq!((again.edits.len(), again.summary), (0, vec!["U2, U3 and U4 are laid out like U5 already".to_owned()]));
}

#[test]
fn t_btool_14_the_component_that_is_named_stays() {
    let mut bench = motors();
    let transistor = change(&mut bench, "Q6");
    (transistor.at, transistor.angle, transistor.is_placed) = (mm(60.0, 30.0), Angle::from_degrees(90), true);
    let before = bench.settled();
    let (after, outcome) = before.used(&repeat(ALL, &["Q6"]));
    assert_eq!((outcome.summary[0].as_str(), remarks(&outcome)), ("U4 is laid out like U5", Default::default()));
    assert_eq!(around(&after, "U4"), around(&after, "U5"));
    let stays = |reference: &&str| found(&after.state, reference) == found(&before.state, reference);
    assert!(["Q6", "U2", "Q8", "U3", "Q7"].iter().all(stays));

    let refused = |to: &[&str]| before.work_out(&repeat(ALL, to)).unwrap_err().to_string();
    assert_eq!(refused(&["Q5"]), "to names Q5, which is one of the chosen components");
    assert_eq!(refused(&["Q6", "U4"]), "to names Q6 and U4, which are in the same group");
    let nothing = before.work_out(&repeat(ALL, &[INPUT])).unwrap();
    assert_eq!(sentences(&nothing.left_out), ["C13 is in no group that is wired like the chosen components"]);
    assert!(nothing.edits.is_empty());
}

/// A track of another net among the second channel, seen from its driver.
fn foreign(bench: &mut Bench, layer: &str, from: [f64; 2], to: [f64; 2]) {
    bench.scene.track_of("SDA", layer, in_second(from), in_second(to));
}

#[test]
fn t_btool_14_what_cannot_lie_like_that_is_left_out_and_named() {
    let without_place: Change = |bench| {
        let driver = change(bench, "U4");
        (driver.at, driver.is_placed) = (mm(105.0, 50.0), false);
    };
    let locked: Change = |bench| {
        let transistor = change(bench, "Q6");
        (transistor.at, transistor.is_placed, transistor.is_locked) = (mm(90.0, 20.0), true, true);
    };
    let at_the_edge: Change = |bench| change(bench, "U4").at = mm(85.0, 84.0);
    // Where a pad of R13 is wanted, and from where a via is.
    let below_a_pad: Change = |bench| foreign(bench, "F.Cu", [3.6, 0.5], [3.8, 0.5]);
    let beside_a_via: Change = |bench| foreign(bench, "B.Cu", [16.0, -6.0], [30.0, -6.0]);
    let cases = [
        (without_place, "U4 was left out, because it has no place yet to go by", "U2 and U3"),
        (locked, "U4 was left out, because Q6 is locked and stands elsewhere", "U2 and U3"),
        (at_the_edge, "U4 was left out, because J1 would stick out of the board", "U2 and U3"),
        (below_a_pad, "U4 was left out, because R13 would be too close to copper of another net", "U2 and U3"),
        (beside_a_via, "1 via of GND would be too close to copper of another net", "U2, U3 and U4"),
    ];
    for (change, expected, laid_out) in cases {
        let mut bench = motors();
        change(&mut bench);
        let (after, outcome) = bench.settled().used(&repeat(ALL, &[]));
        assert_eq!(sentences(&outcome.left_out), [expected]);
        assert_eq!(outcome.summary[0], format!("{laid_out} are laid out like U5"));
        let harmless = [BoardRule::UnconnectedItems, BoardRule::TrackDangling, BoardRule::NotPlaced];
        assert!(after.broken_rules().iter().all(|rule| harmless.contains(rule)), "{:?}", after.broken_rules());
    }
}

#[test]
fn t_btool_14_an_area_that_would_not_give_way_is_left_out() {
    let mut bench = motors();
    area(&mut bench, "VBAT", &["F.Cu"], &rectangle([7.6, 3.7], [9.4, 4.5]).map(in_first), 2);
    // Of the second channel it covers the same place, and it reaches further.
    area(&mut bench, "VBAT", &["F.Cu"], &rectangle([40.0, 27.0], [58.0, 45.0]), 2);
    let outcome = bench.settled().work_out(&repeat(ALL, &[])).unwrap();
    let reason = "1 area of VBAT would overlap another one, and neither would give way";
    assert_eq!(sentences(&outcome.left_out), [reason]);
}

#[test]
fn t_btool_14_a_later_change_is_repeated_as_well() {
    let (laid_out, _) = motors().settled().used(&repeat(ALL, &[]));
    let gate = laid_out.tracks().iter().find(|track| track.net == Some("GATEH1".into())).unwrap();
    let wider = Track { width: long(0.3), ..(**gate).clone() };
    let changed = laid_out.after(&[BoardEdit::Lay { tracks: vec![wider], vias: Vec::new() }]);
    let (after, outcome) = changed.used(&repeat(ALL, &[]));
    let told = ["U2, U3 and U4 are laid out like U5", "3 tracks were added", "3 tracks were removed"];
    assert_eq!(outcome.summary, told);
    assert_eq!(remarks(&outcome), <[Vec<String>; 3]>::default());
    assert_eq!(around(&after, "U4"), around(&after, "U5"));
}

#[test]
fn t_btool_14_what_leads_on_to_others_is_not_laid_twice() {
    let (laid_out, _) = motors().settled().used(&repeat(ALL, &[]));
    // From the upper transistor to where the way from the driver ends.
    let ends = [[8.9, 0.5], [8.9, -0.5]].map(in_second);
    let old = laid_out.tracks().iter().find(|track| [track.from, track.to] == ends).unwrap();
    let (vias, areas, texts, drawings, loose) = Default::default();
    let delete = BoardEdit::Delete { tracks: vec![old.id], vias, areas, texts, drawings, loose };
    let corner = in_second([9.4, 0.0]);
    let part = |from, to| Track { id: TrackId::new(), from, to, ..(**old).clone() };
    let tracks = vec![part(ends[0], corner), part(corner, ends[1])];
    let changed = laid_out.after(&[delete, BoardEdit::Lay { tracks, vias: Vec::new() }]);
    let outcome = changed.work_out(&repeat(&["Q5", "R6"], &["Q6"])).unwrap();
    assert_eq!((outcome.edits.len(), outcome.summary), (0, vec!["Q6 is laid out like Q5 already".to_owned()]));
}

#[test]
fn t_btool_14_what_is_missing_in_the_layout_is_named() {
    let mut bench = motors();
    let capacitor = change(&mut bench, "C2");
    (capacitor.at, capacitor.is_placed) = (mm(105.0, 50.0), false);
    let outcome = bench.settled().work_out(&repeat(&ALL[..11], &[])).unwrap();
    assert_eq!(sentences(&outcome.left_out), ["C2 has no place yet that could be repeated"]);
    assert_eq!(sentences(&outcome.to_check), ["J3 has a like in every group, but was not chosen"]);
}
