//! T-DRC-21 and T-DRC-22: tracks and vias that are too narrow for the current of their net.

use std::sync::Arc;

use allsmith_board_checker::{Currents, NotJudged};
use allsmith_copper_geometry::testing::{Scene, long, pad, rectangle, round, surface_pad};
use allsmith_electronics_model::{Length, PadKind, Point, Side};
use allsmith_electronics_state::{BoardItem, BoardProblem, BoardRule, Severity};

use crate::support::{
    ampere, at, board, carrying, filled, last_track, last_via, of_rule, of_rule_with, region, sizes, state, texts,
};

/// The board of the worked example gets 20 K warmer.
fn board_with_current(current: f64) -> Scene {
    let mut scene = board();
    carrying(&mut scene, current);
    scene.board.rules.warmer_by = 20;
    scene
}

fn of_tracks(scene: &Scene) -> Vec<BoardProblem> {
    of_rule(scene, BoardRule::TrackCurrent)
}

fn of_vias(scene: &Scene) -> Vec<BoardProblem> {
    of_rule(scene, BoardRule::ViaCurrent)
}

/// How wide a track on this layer has to be, in millimetres. `None` where the tables end.
fn needed(current: f64, warmer_by: u8, layer: &str, thickness: f64) -> Option<f64> {
    let mut scene = Scene::new(4);
    carrying(&mut scene, current);
    scene.board.rules.warmer_by = warmer_by;
    scene.board.copper_thickness.outer = long(thickness);
    scene.board.copper_thickness.inner = long(thickness);
    scene.track(layer, [10.0, 10.0], [30.0, 10.0]);
    last_track(&mut scene).width = Length::from_um(1);
    let (state, copper) = state(&scene);
    let narrow = Currents::new(&state, &copper).too_narrow(&"SDA".into()).unwrap();
    narrow[0].1.map(Length::mm)
}

#[test]
fn t_drc_21_the_wider_of_two_tables_counts() {
    let examples =
        [(5.0, 20, "F.Cu", 0.035, 2.493), (1.0, 10, "B.Cu", 0.035, 0.300), (5.0, 20, "In1.Cu", 0.030, 2.851)];
    for (current, warmer_by, layer, thickness, expected) in examples {
        let width = needed(current, warmer_by, layer, thickness).unwrap();
        assert!((width / expected - 1.0).abs() < 0.01, "{width} mm for {current} A, but {expected} mm are right");
    }
}

#[test]
fn t_drc_21_more_current_less_warmth_and_thinner_copper_need_more() {
    let usual = needed(3.0, 20, "F.Cu", 0.035).unwrap();
    for (current, warmer_by, thickness) in [(3.1, 20, 0.035), (3.0, 19, 0.035), (3.0, 20, 0.034)] {
        assert!(
            needed(current, warmer_by, "F.Cu", thickness).unwrap() > usual,
            "{current} A, {warmer_by} K, {thickness} mm"
        );
    }
    assert_eq!(needed(20.0, 10, "F.Cu", 0.035), None, "the tables end at 10 mm");
    assert!(needed(20.0, 100, "F.Cu", 0.07).is_some());
}

#[test]
fn t_drc_21_what_the_tables_do_not_cover() {
    let judged = |current: Option<f64>| {
        let mut scene = board();
        scene.board.rules.default.current = current.map(ampere);
        scene.track("F.Cu", [10.0, 10.0], [30.0, 10.0]);
        let (state, copper) = state(&scene);
        assert!(of_tracks(&scene).is_empty());
        Currents::new(&state, &copper).too_narrow(&"SDA".into()).unwrap_err()
    };
    assert_eq!((judged(None), judged(Some(21.0))), (NotJudged::NoCurrent, NotJudged::TooMuch(ampere(21.0))));
    assert_eq!(judged(None).to_string(), "has no current in its net class");
    assert_eq!(judged(Some(21.0)).to_string(), "carries 21 A, and IPC-2152 and IPC-2221 end at 20 A");
}

#[test]
fn t_drc_22_one_warning_for_the_narrowest_track() {
    let mut scene = board_with_current(5.0);
    scene.track("F.Cu", [10.0, 10.0], [30.0, 10.0]);
    last_track(&mut scene).width = long(1.0);
    let narrowest = scene.track("F.Cu", [30.0, 10.0], [30.0, 30.0]);
    last_track(&mut scene).width = long(0.5);
    let found = of_tracks(&scene);
    assert_eq!(
        texts(&found),
        ["the track of SDA is 0.5 mm wide, but for 5 A it needs at least 2.494 mm to get no more than 20 K warmer by \
          IPC-2152 and IPC-2221; another track of this net is too narrow, too"]
    );
    let BoardProblem { severity, items, at: place, sizes: measured, .. } = &found[0];
    assert_eq!((*severity, items, *place), (Severity::Warning, &vec![narrowest], at(30.0, 20.0)));
    assert_eq!(*measured, Some(sizes(0.5, 2.494)));

    scene.track("B.Cu", [40.0, 10.0], [60.0, 10.0]);
    assert!(texts(&of_tracks(&scene))[0].ends_with("; 2 other tracks of this net are too narrow, too"));
    for track in &mut scene.board.tracks {
        Arc::make_mut(track).width = long(2.46);
    }
    assert!(of_tracks(&scene).is_empty(), "what misses by less than 2 % is wide enough");
    carrying(&mut scene, 12.0);
    let end = "but for 12 A it needs more than 10 mm to get no more than 20 K warmer";
    assert!(texts(&of_tracks(&scene))[0].contains(end), "{:?}", texts(&of_tracks(&scene)));
}

#[test]
fn t_drc_22_the_current_belongs_to_the_class() {
    let mut scene = board();
    scene.track("F.Cu", [10.0, 10.0], [30.0, 10.0]);
    scene.track_of("VCC", "F.Cu", at(10.0, 20.0), at(30.0, 20.0));
    assert!(of_tracks(&scene).is_empty(), "nobody has said how much there is");
    scene.class(0.2, &["VCC"]);
    scene.board.rules.classes[0].class.current = Some(ampere(5.0));
    let of_net = |net: &str, scene: &Scene| {
        let found = of_tracks(scene);
        assert_eq!(found.len(), 1);
        assert!(found[0].text.starts_with(&format!("the track of {net} is")), "{}", found[0].text);
    };
    of_net("VCC", &scene);
    scene.board.rules.classes[0].class.current = None;
    carrying(&mut scene, 5.0);
    of_net("SDA", &scene);
}

#[test]
fn t_drc_22_a_track_within_other_copper_of_its_net() {
    let mut scene = board_with_current(5.0);
    scene.pad(surface_pad(round(4.0)), [20.0, 20.0], Side::Front);
    scene.track("F.Cu", [19.0, 20.0], [21.0, 20.0]);
    assert!(of_tracks(&scene).is_empty(), "the pad is wide enough");
    scene.track("F.Cu", [20.0, 20.0], [40.0, 20.0]);
    assert_eq!(of_tracks(&scene).len(), 1);

    let area = scene.area(&["F.Cu"], &rectangle([15.0, 15.0], [45.0, 25.0])).clone();
    let whole = filled(&area, "F.Cu", vec![region(&rectangle([15.0, 15.0], [45.0, 25.0]), &[])]);
    assert!(of_rule_with(&scene, vec![whole], BoardRule::TrackCurrent).is_empty(), "so is the area");
    let hole = rectangle([29.0, 18.0], [31.0, 22.0]);
    let with_hole = filled(&area, "F.Cu", vec![region(&rectangle([15.0, 15.0], [45.0, 25.0]), &[&hole])]);
    assert_eq!(of_rule_with(&scene, vec![with_hole], BoardRule::TrackCurrent).len(), 1);
}

/// Two wide tracks, one on each side, and vias of 0.3 mm that join them at these places along them.
fn joined_at(places: &[f64]) -> (Scene, Vec<BoardItem>) {
    let mut scene = board_with_current(5.0);
    for layer in ["F.Cu", "B.Cu"] {
        scene.track(layer, [10.0, 50.0], [90.0, 50.0]);
        last_track(&mut scene).width = long(3.0);
    }
    let vias = places.iter().map(|x| scene.via([*x, 50.0], "F.Cu", "B.Cu")).collect();
    (scene, vias)
}

#[test]
fn t_drc_22_six_vias_do_what_five_do_not() {
    let (scene, vias) = joined_at(&[20.0, 21.0, 22.0, 23.0, 24.0]);
    let found = of_vias(&scene);
    assert_eq!(
        texts(&found),
        ["only 5 vias of SDA join its layers here, but for 5 A it needs at least 6 of them to get no more than 20 K \
          warmer by IPC-2152 and IPC-2221"]
    );
    let mut named = found[0].items.clone();
    named.sort_unstable();
    let mut expected = vias;
    expected.sort_unstable();
    assert_eq!((named, found[0].severity, found[0].layer), (expected, Severity::Warning, None));
    assert!(of_vias(&joined_at(&[20.0, 21.0, 22.0, 23.0, 24.0, 25.0]).0).is_empty());
}

#[test]
fn t_drc_22_vias_help_those_that_are_near() {
    let far = |distance: f64| {
        let near = [20.0, 21.0, 22.0];
        joined_at(&[near, near.map(|x| x + 2.0 + distance)].concat()).0
    };
    assert!(of_vias(&far(5.0)).is_empty());
    let found = of_vias(&far(6.0));
    assert_eq!(found[0].items.len(), 3);
    let more = "; there are too few at another place of this net, too";
    assert!(found[0].text.starts_with("only 3 vias of SDA join") && found[0].text.ends_with(more), "{}", found[0].text);

    let (single, _) = joined_at(&[20.0]);
    let text = &of_vias(&single)[0].text;
    assert!(text.starts_with("only one via of SDA joins its layers here, but for 5 A it needs at least 6"), "{text}");
}

#[test]
fn t_drc_22_larger_holes_carry_more() {
    let (mut scene, _) = joined_at(&[20.0, 22.0]);
    assert_eq!(of_vias(&scene).len(), 1);
    for via in &mut scene.board.vias {
        (Arc::make_mut(via).diameter, Arc::make_mut(via).hole) = (long(1.4), long(0.9));
    }
    assert!(of_vias(&scene).is_empty());
    last_via(&mut scene).hole = long(0.5);
    assert_eq!(of_vias(&scene).len(), 1);
}

#[test]
fn t_drc_22_a_via_that_joins_nothing_carries_nothing() {
    let (mut scene, _) = joined_at(&[]);
    scene.via([20.0, 60.0], "F.Cu", "B.Cu");
    scene.track("F.Cu", [20.0, 60.0], [40.0, 60.0]);
    assert!(of_vias(&scene).is_empty(), "it leads to the back, where nothing goes on");
    let through = pad(PadKind::Through, Point::ORIGIN, round(1.6), &["*.Cu"]);
    scene.pad(through, [85.0, 50.0], Side::Front);
    scene.via([20.0, 50.0], "F.Cu", "B.Cu");
    assert!(of_vias(&scene).is_empty(), "a pin joins both sides already");
}

/// Areas on both sides that cover the board, and vias at these places.
#[test]
fn t_drc_22_areas_spread_a_current_over_all_vias_between_them() {
    let found = |places: &[[f64; 2]]| {
        let mut scene = board_with_current(5.0);
        for at in places {
            scene.via(*at, "F.Cu", "B.Cu");
        }
        let whole = rectangle([1.0, 1.0], [99.0, 99.0]);
        let area = scene.area(&["F.Cu", "B.Cu"], &whole).clone();
        let areas = ["F.Cu", "B.Cu"].map(|layer| filled(&area, layer, vec![region(&whole, &[])]));
        of_rule_with(&scene, areas.into(), BoardRule::ViaCurrent)
    };
    let corners = [[10.0, 10.0], [90.0, 10.0], [90.0, 90.0], [10.0, 90.0], [50.0, 10.0]];
    assert_eq!(texts(&found(&corners)).len(), 1);
    assert!(found(&[&corners[..], &[[50.0, 90.0]]].concat()).is_empty());
}
