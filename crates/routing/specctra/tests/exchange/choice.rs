//! T-DSN-01: which nets the router connects, and what it only has to avoid.

use std::sync::Arc;

use allsmith_copper_geometry::testing::{Scene, footprint, mm, placed, points, rectangle, round, surface_pad};
use allsmith_electronics_model::{CopperLayer, Region, Side};
use allsmith_electronics_state::{FilledArea, PlacedFootprint};

use crate::support::{List, board, file, input, input_with, net_of};

/// Each net has two pads, one above the other.
fn with_nets(nets: &[&str]) -> Scene {
    let mut scene = board(2);
    for (index, net) in nets.iter().enumerate() {
        for y in [0.0, 5.0] {
            scene.pad_of(net, surface_pad(round(0.5)), [index as f64, y], Side::Front);
        }
    }
    scene
}

#[test]
fn t_dsn_01_the_router_connects_all_nets_or_the_chosen_ones() {
    let scene = with_nets(&["E", "B", "A", "D", "C"]);
    for (name, chosen, expected) in [
        ("all nets", None, vec!["A", "B", "C", "D", "E"]),
        ("three nets", Some(&["A", "C", "E"][..]), vec!["A", "C", "E"]),
        ("a net that the board does not have", Some(&["C", "F"][..]), vec!["C"]),
    ] {
        let input = input_with(&scene, Vec::new(), chosen);
        let file = List::read(&input.file);
        assert_eq!(input.open, expected.len(), "{name}");
        for (index, net) in expected.iter().enumerate() {
            let label = format!("N{}", index + 1);
            assert_eq!(net_of(&input, &label), Some((*net).into()), "{name}");
            assert_eq!(file.pins(&label).len(), 2, "{name}");
            file.class_of(&label);
        }
        // Each pad of the others is a net of its own, so there is nothing to connect.
        let others = &file.all("network net")[expected.len()..];
        assert_eq!(others.len(), 2 * (5 - expected.len()), "{name}");
        for net in others {
            assert_eq!(file.pins(net.word(1)).len(), 1, "{name}");
            assert_eq!(net_of(&input, net.word(1)), None, "{name}");
        }
        assert_eq!(file.all("placement component").len(), 10, "{name}: every pad is in the way");
    }
}

#[test]
fn t_dsn_01_what_a_net_that_is_not_to_be_routed_has_joined_stays_joined() {
    let mut scene = with_nets(&["A", "B"]);
    scene.track_of("B", "F.Cu", mm(1.0, 0.0), mm(1.0, 5.0));
    scene.track_of("B", "B.Cu", mm(3.0, 0.0), mm(3.0, 5.0));
    let file = file(&scene, &["A"]);
    assert_eq!((file.pins("N1"), file.pins("N2")), (vec!["C1-P1", "C2-P1"], vec!["C3-P1", "C4-P1"]));
    let nets: Vec<_> = file.all("wiring wire net").iter().map(|net| net.word(1)).collect();
    assert_eq!(nets, ["N2", "N3"]);
    assert_eq!(file.texts("network net")[2], "net N3", "a track alone has no pin");
}

#[test]
fn t_dsn_01_components_without_a_place_are_left_out_and_named() {
    let mut scene = with_nets(&["A"]);
    for (reference, is_placed) in [("R7", false), ("R8", true), ("C\"3", false)] {
        let pads = footprint(vec![surface_pad(round(0.5))]);
        let part = placed(pads, mm(8.0, 8.0), 0, Side::Front);
        scene.footprint(PlacedFootprint {
            reference: reference.into(),
            nets: vec![Some("A".into())],
            is_placed,
            ..part
        });
    }
    let input = input(&scene, &["A"]);
    let file = List::read(&input.file);
    assert_eq!(input.left_out, ["R7", "C\"3"]);
    assert_eq!((file.all("placement component").len(), file.pins("N1").len()), (3, 3));
    assert_eq!(input.open, 2, "a connection to what has no place cannot be laid");
}

#[test]
fn t_dsn_01_nothing_is_open_once_all_is_connected() {
    let mut scene = with_nets(&["A", "B"]);
    assert_eq!(input_with(&scene, Vec::new(), None).open, 2);
    scene.track_of("A", "F.Cu", mm(0.0, 0.0), mm(0.0, 5.0));
    assert_eq!(input_with(&scene, Vec::new(), None).open, 1);
    scene.track_of("B", "F.Cu", mm(1.0, 0.0), mm(1.0, 5.0));
    let input = input_with(&scene, Vec::new(), None);
    assert_eq!((input.open, net_of(&input, "N1")), (0, None));
}

/// The router may cut a copper area with a track. It can only join the parts again when it knows the net.
#[test]
fn t_dsn_01_a_net_with_an_area_is_routed_even_when_it_is_connected() {
    let mut scene = with_nets(&["A", "B"]);
    let corners = rectangle([-1.0, -1.0], [0.5, 6.0]);
    let area = scene.area_of("A", &["F.Cu"], &corners).id;
    let pieces = vec![Region { outline: points(&corners), holes: Vec::new() }];
    let (layer, net) = (CopperLayer::FRONT, Some("A".into()));
    let filled = |pieces| Arc::new(FilledArea { area, layer, net: net.clone(), pieces, islands: Vec::new(), mark: 0 });
    let joined = input_with(&scene, vec![filled(pieces)], None);
    assert_eq!((joined.open, net_of(&joined, "N1")), (1, Some("A".into())));
    let not_filled = input_with(&scene, vec![filled(Vec::new())], None);
    assert_eq!(not_filled.open, 2);
}
