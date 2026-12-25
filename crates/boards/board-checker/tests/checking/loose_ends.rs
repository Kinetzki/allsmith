//! Tracks and vias that lead nowhere.

use std::sync::Arc;

use allsmith_copper_geometry::testing::{Scene, footprint, long, mm, placed, points, rectangle, round, surface_pad};
use allsmith_electronics_model::{LayerDrawing, Region, Shape, Side};
use allsmith_electronics_state::{BoardItem, BoardRule, FilledArea, Severity};

use crate::support::{at, board, last_track, last_via, of_rule, of_rule_with};

fn loose_tracks(scene: &Scene) -> Vec<(BoardItem, allsmith_electronics_model::Point)> {
    let found = of_rule(scene, BoardRule::TrackDangling);
    found.iter().map(|problem| (problem.items[0], problem.at)).collect()
}

#[test]
fn a_track_needs_something_at_both_ends() {
    let mut scene = board();
    let track = scene.track("F.Cu", [10.0, 10.0], [20.0, 10.0]);
    assert_eq!(loose_tracks(&scene), [(track, at(10.0, 10.0))], "the first end comes first");
    scene.pad(surface_pad(round(1.0)), [10.0, 10.0], Side::Front);
    assert_eq!(loose_tracks(&scene), [(track, at(20.0, 10.0))]);
    scene.via([20.0, 10.0], "F.Cu", "B.Cu");
    assert_eq!(loose_tracks(&scene), []);

    let found = of_rule(&board_with_loose_track(), BoardRule::TrackDangling);
    assert_eq!((found[0].severity, &*found[0].text), (Severity::Warning, "the track of SDA has a loose end"));
}

fn board_with_loose_track() -> Scene {
    let mut scene = board();
    scene.track("F.Cu", [10.0, 10.0], [20.0, 10.0]);
    scene
}

#[test]
fn an_end_on_another_track_is_held_wherever_it_lies() {
    let mut scene = board();
    scene.pad(surface_pad(round(1.0)), [10.0, 10.0], Side::Front);
    scene.pad(surface_pad(round(1.0)), [20.0, 10.0], Side::Front);
    scene.pad(surface_pad(round(1.0)), [15.0, 20.0], Side::Front);
    scene.track("F.Cu", [10.0, 10.0], [20.0, 10.0]);
    scene.track("F.Cu", [15.0, 20.0], [15.0, 10.05]);
    assert_eq!(loose_tracks(&scene), []);
    let other_side = scene.track("B.Cu", [15.0, 20.0], [15.0, 10.0]);
    assert_eq!(loose_tracks(&scene), [(other_side, at(15.0, 20.0))]);
}

#[test]
fn a_piece_within_the_end_of_a_wide_track_holds_only_one_of_its_ends() {
    let mut scene = board();
    scene.pad(surface_pad(round(3.0)), [10.0, 10.0], Side::Front);
    let wide = scene.track("F.Cu", [10.0, 10.0], [20.0, 10.0]);
    last_track(&mut scene).width = long(2.0);
    let short = scene.track("F.Cu", [20.0, 10.0], [20.3, 10.0]);
    assert_eq!(loose_tracks(&scene), [(short, at(20.3, 10.0))]);
    assert_eq!(loose_tracks(&scene).iter().filter(|(item, _)| *item == wide).count(), 0);
}

#[test]
fn a_via_joins_two_layers() {
    let loose = |scene: &Scene| of_rule(scene, BoardRule::ViaDangling).len();
    let mut scene = board();
    let via = scene.via([10.0, 10.0], "F.Cu", "B.Cu");
    let found = of_rule(&scene, BoardRule::ViaDangling);
    assert_eq!((&found[0].items, found[0].at, found[0].layer), (&vec![via], at(10.0, 10.0), None));
    assert_eq!((found[0].severity, &*found[0].text), (Severity::Warning, "the via of SDA joins no two layers"));
    scene.track("F.Cu", [10.0, 10.0], [20.0, 10.0]);
    assert_eq!(loose(&scene), 1);
    scene.track("B.Cu", [10.0, 10.0], [20.0, 10.0]);
    assert_eq!(loose(&scene), 0);

    let mut scene = board();
    scene.via([10.0, 10.0], "F.Cu", "B.Cu");
    last_via(&mut scene).net = None;
    assert_eq!(loose(&scene), 0, "one that belongs to nothing may stand alone");
}

#[test]
fn a_track_that_passes_by_does_not_hold_a_via() {
    let mut scene = board();
    scene.via([10.0, 10.0], "F.Cu", "B.Cu");
    scene.track("F.Cu", [10.0, 10.0], [5.0, 10.0]);
    // It leads around the via, from above to the right.
    scene.track("B.Cu", [10.0, 12.0], [12.0, 10.0]);
    assert_eq!(of_rule(&scene, BoardRule::ViaDangling).len(), 1);
}

#[test]
fn what_a_component_draws_holds_no_end() {
    let mut scene = board();
    scene.pad(surface_pad(round(1.0)), [10.0, 10.0], Side::Front);
    let track = scene.track("F.Cu", [10.0, 10.0], [20.0, 10.0]);
    let mut dash = footprint(Vec::new());
    dash.drawings.push(LayerDrawing {
        layer: "F.Cu".parse().unwrap(),
        shape: Shape::Lines { points: vec![mm(0.0, -1.0), mm(0.0, 1.0)] },
        width: long(0.2),
        filled: false,
    });
    scene.footprint(placed(dash, mm(20.0, 10.0), 0, Side::Front));
    assert_eq!(loose_tracks(&scene), [(track, at(20.0, 10.0))]);
}

#[test]
fn a_via_joins_whatever_it_touches() {
    let loose_vias = |net: &str, has_pads: bool| {
        let mut scene = board();
        scene.via([10.0, 10.0], "F.Cu", "B.Cu");
        for (side, layer) in [(Side::Front, "F.Cu"), (Side::Back, "B.Cu")] {
            if has_pads {
                scene.pad_of(net, surface_pad(round(1.0)), [10.0, 10.0], side);
            } else {
                scene.track_of(net, layer, at(10.0, 10.0), at(20.0, 10.0));
            }
        }
        of_rule(&scene, BoardRule::ViaDangling).len()
    };
    assert_eq!(loose_vias("SDA", true), 0, "between pads of its net");
    assert_eq!(loose_vias("GND", true), 0, "between pads of another net");
    assert_eq!(loose_vias("SDA", false), 0, "between tracks of its net");
    assert_eq!(loose_vias("GND", false), 0, "between tracks of another net");
}

#[test]
fn copper_areas_hold_ends_and_vias() {
    let mut scene = board();
    scene.track("F.Cu", [10.0, 10.0], [20.0, 10.0]);
    let track = scene.track("B.Cu", [10.0, 10.0], [40.0, 10.0]);
    scene.via([20.0, 10.0], "F.Cu", "B.Cu");
    let mut fill = |net: &str, layer: &str| {
        let area = scene.area_of(net, &[layer], &rectangle([5.0, 5.0], [25.0, 25.0])).id;
        let pieces = vec![Region { outline: points(&rectangle([5.0, 5.0], [25.0, 25.0])), holes: Vec::new() }];
        let layer = layer.parse().unwrap();
        Arc::new(FilledArea { area, layer, net: Some(net.into()), pieces, islands: Vec::new(), mark: 0 })
    };
    let own = vec![fill("SDA", "F.Cu"), fill("SDA", "B.Cu")];
    let foreign = vec![fill("GND", "F.Cu")];
    let found = of_rule_with(&scene, own.clone(), BoardRule::TrackDangling);
    assert_eq!(
        found.iter().map(|problem| (problem.items[0], problem.at)).collect::<Vec<_>>(),
        [(track, at(40.0, 10.0))]
    );
    assert_eq!(of_rule_with(&scene, foreign, BoardRule::TrackDangling).len(), 2);

    let mut above = board();
    above.track("F.Cu", [10.0, 10.0], [20.0, 10.0]);
    let on_back = of_rule_with(&above, own[1..].to_vec(), BoardRule::TrackDangling);
    assert_eq!(on_back.len(), 1, "the area lies on the other layer");

    let mut alone = board();
    alone.via([20.0, 10.0], "F.Cu", "B.Cu");
    let on = |areas: &[Arc<FilledArea>]| of_rule_with(&alone, areas.to_vec(), BoardRule::ViaDangling).len();
    assert_eq!([on(&own[..1]), on(&own)], [1, 0]);
}
