//! T-DRC-23: tracks that cross a cut in the ground of the next layer.

use std::sync::Arc;

use allsmith_copper_geometry::testing::{Scene, long, pad, rectangle, round};
use allsmith_electronics_model::{NetName, PadKind, Point, Region, Side};
use allsmith_electronics_state::{BoardItem, BoardProblem, BoardRule, FilledArea, Severity};

use crate::support::{at, board, filled, of_rule_with, region, texts};

const EDGE: [[f64; 2]; 2] = [[1.0, 1.0], [99.0, 99.0]];

/// Ground on this layer, all over the board but for these holes.
fn ground(scene: &mut Scene, net: &str, layer: &str, holes: &[[[f64; 2]; 2]]) -> Arc<FilledArea> {
    let holes: Vec<_> = holes.iter().map(|[from, to]| rectangle(*from, *to)).collect();
    let holes: Vec<&[[f64; 2]]> = holes.iter().map(<[_; 4]>::as_slice).collect();
    let outline = rectangle(EDGE[0], EDGE[1]);
    pieces(scene, net, layer, vec![region(&outline, &holes)])
}

fn pieces(scene: &mut Scene, net: &str, layer: &str, pieces: Vec<Region>) -> Arc<FilledArea> {
    let area = scene.area_of(net, &[layer], &rectangle(EDGE[0], EDGE[1])).clone();
    filled(&area, layer, pieces)
}

/// Four layers and a track on the front from the left to the right.
fn crossed() -> (Scene, BoardItem) {
    let mut scene = board();
    scene.board.copper_layers = 4;
    let track = scene.track("F.Cu", [30.0, 50.0], [70.0, 50.0]);
    (scene, track)
}

fn cuts(scene: &Scene, areas: &[Arc<FilledArea>]) -> Vec<BoardProblem> {
    of_rule_with(scene, areas.to_vec(), BoardRule::GroundCut)
}

/// What comes of a slot from one corner to the other.
fn over(from: [f64; 2], to: [f64; 2]) -> Vec<BoardProblem> {
    let (mut scene, _) = crossed();
    let ground = ground(&mut scene, "GND", "In1.Cu", &[[from, to]]);
    cuts(&scene, &[ground])
}

#[test]
fn t_drc_23_a_track_over_a_slot_in_the_ground() {
    let (mut scene, track) = crossed();
    let ground = ground(&mut scene, "GND", "In1.Cu", &[[[48.0, 20.0], [52.0, 80.0]]]);
    let found = cuts(&scene, &[ground]);
    assert_eq!(
        texts(&found),
        ["the track of SDA crosses a cut of 4 mm in the ground on In1.Cu, and what flows back has to go at least \
          60.3 mm around it"]
    );
    let BoardProblem { severity, items, at: place, layer, .. } = &found[0];
    assert_eq!((*severity, items, *place), (Severity::Warning, &vec![track], at(50.0, 50.0)));
    assert_eq!(*layer, Some("F.Cu".parse().unwrap()));
}

#[test]
fn t_drc_23_the_way_around_counts_and_not_the_width() {
    assert_eq!(over([49.9, 20.0], [50.1, 80.0]).len(), 1, "0.2 mm wide and 60 mm long");
    assert_eq!(over([48.5, 48.5], [51.5, 51.5]).len(), 0, "a short way leads around it");
    assert_eq!(over([48.5, 48.5], [51.5, 80.0]).len(), 0, "at least on one side");
    assert_eq!(over([45.0, 48.5], [55.0, 51.5]).len(), 1);
    assert_eq!(over([48.0, 55.0], [52.0, 80.0]).len(), 0, "the track passes by");
}

#[test]
fn t_drc_23_what_counts_as_ground() {
    let found = |net: &str| {
        let (mut scene, _) = crossed();
        let ground = ground(&mut scene, net, "In1.Cu", &[[[48.0, 20.0], [52.0, 80.0]]]);
        cuts(&scene, &[ground]).len()
    };
    let grounds = ["GND", "AGND", "/GND", "/Power/VSS", "VSS", "vssa", "GNDA", "Earth"];
    assert_eq!(grounds.map(found), [1; 8]);
    assert_eq!(["VCC", "+5V", "VSSX", "/GND/OUT"].map(found), [0; 4]);
    assert!(NetName::new("/Power/GND").is_ground());
}

#[test]
fn t_drc_23_without_ground_there_is_no_cut() {
    let (scene, _) = crossed();
    assert!(cuts(&scene, &[]).is_empty());
    let (mut scene, _) = crossed();
    let on_the_back = ground(&mut scene, "GND", "B.Cu", &[[[48.0, 20.0], [52.0, 80.0]]]);
    assert!(cuts(&scene, &[on_the_back]).is_empty(), "two layers lie between them");
    let (mut scene, _) = crossed();
    let left = pieces(&mut scene, "GND", "In1.Cu", vec![region(&rectangle([1.0, 1.0], [40.0, 99.0]), &[])]);
    assert!(cuts(&scene, &[left]).is_empty(), "the track does not come back to it");
}

#[test]
fn t_drc_23_between_two_pieces_of_ground() {
    let halves = |scene: &mut Scene, nets: [&str; 2]| {
        let [left, right] =
            [[1.0, 49.0], [50.0, 99.0]].map(|[from, to]| region(&rectangle([from, 1.0], [to, 99.0]), &[]));
        if nets[0] == nets[1] {
            return vec![pieces(scene, nets[0], "In1.Cu", vec![left, right])];
        }
        vec![pieces(scene, nets[0], "In1.Cu", vec![left]), pieces(scene, nets[1], "In1.Cu", vec![right])]
    };
    for nets in [["GND", "GND"], ["AGND", "DGND"]] {
        let (mut scene, _) = crossed();
        let areas = halves(&mut scene, nets);
        let expected = "the track of SDA crosses a cut of 1 mm between two pieces of the ground on In1.Cu";
        assert_eq!(texts(&cuts(&scene, &areas)), [expected]);
    }
}

#[test]
fn t_drc_23_a_track_goes_on_in_the_next_one() {
    let mut scene = board();
    scene.board.copper_layers = 4;
    // One corner lies within the slot, and a third track leads to nowhere from there.
    let corners = [at(30.0, 50.0), at(50.0, 50.0), at(70.0, 60.0)];
    let tracks = [0, 1].map(|index| scene.track_of("CLK", "F.Cu", corners[index], corners[index + 1]));
    scene.track_of("CLK", "F.Cu", corners[1], at(50.0, 55.0));
    let ground = ground(&mut scene, "GND", "In1.Cu", &[[[48.0, 20.0], [52.0, 80.0]]]);
    let found = cuts(&scene, &[ground]);
    assert_eq!(found.len(), 1);
    assert!(tracks.iter().all(|track| found[0].items.contains(track)));
    assert!(found[0].text.starts_with("the track of CLK crosses a cut of 4.123 mm"), "{}", found[0].text);
}

#[test]
fn t_drc_23_each_net_is_named_once_at_its_worst_cut() {
    let (mut scene, _) = crossed();
    scene.track_of("SCL", "F.Cu", at(30.0, 40.0), at(70.0, 40.0));
    let slots = [[[35.0, 30.0], [36.0, 60.0]], [[50.0, 10.0], [51.0, 90.0]], [[60.0, 47.0], [61.0, 53.0]]];
    let ground = ground(&mut scene, "GND", "In1.Cu", &slots);
    let found = cuts(&scene, &[ground]);
    let ends: Vec<_> = found.iter().map(|problem| (problem.at.mm()[0], problem.text.split("; ").nth(1))).collect();
    let [another, two] = ["it crosses another cut, too", "it crosses 2 other cuts, too"];
    assert_eq!(ends, [(50.5, Some(another)), (50.5, Some(two))], "{:?}", texts(&found));
}

#[test]
fn t_drc_23_ground_on_either_side_is_enough() {
    let mut scene = board();
    scene.board.copper_layers = 4;
    scene.track("In2.Cu", [30.0, 50.0], [70.0, 50.0]);
    let slot = [[48.0, 20.0], [52.0, 80.0]];
    let above = ground(&mut scene, "GND", "In1.Cu", &[slot]);
    let whole = ground(&mut scene, "GND", "B.Cu", &[]);
    assert!(cuts(&scene, &[above.clone(), whole]).is_empty());
    let below = ground(&mut scene, "GND", "B.Cu", &[slot]);
    let found = cuts(&scene, &[above, below]);
    assert!(found[0].text.contains("in the ground on In1.Cu and B.Cu"), "{:?}", texts(&found));
}

#[test]
fn t_drc_23_holes_of_its_own_net_are_no_cut() {
    let slot = [[44.0, 49.0], [56.0, 51.0]];
    let with_vias = |net: &str| {
        let (mut scene, _) = crossed();
        for x in [45.0, 47.0, 49.0, 51.0, 53.0, 55.0] {
            scene.via_of(net, [x, 50.0], "F.Cu", "B.Cu");
        }
        let ground = ground(&mut scene, "GND", "In1.Cu", &[slot]);
        cuts(&scene, &[ground]).len()
    };
    assert_eq!([with_vias("SDA"), with_vias("SCL")], [0, 1]);
    let with_pins = |kind: PadKind| {
        let (mut scene, _) = crossed();
        for x in [45.0, 50.0, 55.0] {
            scene.pad(pad(kind, Point::ORIGIN, round(1.0), &["*.Cu"]), [x, 50.0], Side::Front);
        }
        let ground = ground(&mut scene, "GND", "In1.Cu", &[slot]);
        cuts(&scene, &[ground]).len()
    };
    assert_eq!([with_pins(PadKind::Through), with_pins(PadKind::Surface)], [0, 1]);
}

#[test]
fn t_drc_23_ground_itself_is_left_alone() {
    let mut scene = board();
    scene.board.copper_layers = 4;
    scene.track_of("GND", "F.Cu", at(30.0, 50.0), at(70.0, 50.0));
    let ground = ground(&mut scene, "GND", "In1.Cu", &[[[48.0, 20.0], [52.0, 80.0]]]);
    assert!(cuts(&scene, &[ground]).is_empty());
}

#[test]
fn t_drc_23_on_two_layers_a_class_has_to_ask_for_it() {
    let mut scene = board();
    scene.track("F.Cu", [30.0, 50.0], [70.0, 50.0]);
    scene.track_of("USB_DP", "F.Cu", at(30.0, 40.0), at(70.0, 40.0));
    let ground = ground(&mut scene, "GND", "B.Cu", &[[[48.0, 20.0], [52.0, 80.0]]]);
    let areas = [ground];
    assert!(cuts(&scene, &areas).is_empty(), "nearly every track crosses one there");
    scene.class(0.2, &["USB_DP"]);
    scene.board.rules.classes[0].class.needs_ground = true;
    let found = cuts(&scene, &areas);
    assert_eq!(found.len(), 1);
    assert!(found[0].text.starts_with("the track of USB_DP crosses a cut of 4 mm in the ground on B.Cu"));
    scene.board.rules.default.needs_ground = true;
    assert_eq!(cuts(&scene, &areas).len(), 2);
}

#[test]
fn t_drc_23_wide_tracks_are_followed_along_their_middle() {
    let (mut scene, _) = crossed();
    Arc::make_mut(&mut scene.board.tracks[0]).width = long(5.0);
    let ground = ground(&mut scene, "GND", "In1.Cu", &[[[40.0, 51.0], [60.0, 60.0]]]);
    assert!(cuts(&scene, &[ground]).is_empty());
}
