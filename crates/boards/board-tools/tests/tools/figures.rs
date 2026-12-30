//! T-BTOOL-03: what there is on a board, in numbers.

use std::sync::Arc;

use allsmith_board_tools::{BoardFigures, ComponentFigures, HoleFigures, figures};
use allsmith_copper_geometry::testing::{long, mm, pad, rectangle, round, size};
use allsmith_electronics_model::{CopperThickness, PadKind, PadShape, Side};
use allsmith_electronics_state::Outline;

use crate::bench::Bench;

fn told(bench: &Bench) -> BoardFigures {
    figures(&bench.state(), &bench.scene.copper())
}

/// 60 x 40 mm with a window of 10 x 10 mm.
fn small() -> Bench {
    let mut bench = Bench::new();
    bench.scene.edge(&rectangle([0.0, 0.0], [60.0, 40.0]), &[&rectangle([20.0, 20.0], [30.0, 30.0])]);
    bench
}

#[test]
fn t_btool_03_size_and_area_without_the_window() {
    let told = told(&small());
    assert_eq!((told.size, told.area, told.copper_layers), (Some(size(60.0, 40.0)), Some(2_300.0), 2));
}

#[test]
fn t_btool_03_without_an_outline_there_is_no_size() {
    let mut bench = Bench::new();
    bench.scene.outline = Outline::Missing { reason: "None is drawn.".into() };
    let told = told(&bench);
    assert_eq!((told.size, told.area), (None, None));
    assert!(told.extra_costs.reasons.is_empty(), "{told:?}");
}

#[test]
fn t_btool_03_counts_of_components_and_holes() {
    let mut bench = small();
    bench.component("R1", [3.0, 1.5], [10.0, 10.0]);
    bench.component("R2", [3.0, 1.5], [10.0, 20.0]).side = Side::Back;
    bench.component("R3", [3.0, 1.5], [200.0, 0.0]).is_placed = false;
    bench.loose("H1", [4.0, 4.0], [50.0, 30.0]);
    let told_before = told(&bench);
    assert_eq!(told_before.components, ComponentFigures { front: 1, back: 1, without_place: 1, loose: 1 });
    assert!(told_before.holes.is_empty());

    let all = ["*.Cu", "*.Mask"];
    let mut slot = pad(PadKind::Through, mm(0.0, 0.0), PadShape::Oval { size: size(3.0, 2.0) }, &all);
    slot.hole = Some(size(2.0, 1.0));
    bench.scene.pad(slot, [40.0, 10.0], Side::Front);
    for x in [44.0, 47.0] {
        bench.scene.pad(pad(PadKind::Through, mm(0.0, 0.0), round(1.8), &all), [x, 10.0], Side::Front);
    }
    bench.scene.pad(pad(PadKind::Hole, mm(0.0, 0.0), round(1.0), &all), [50.0, 10.0], Side::Front);
    bench.scene.via([5.0, 5.0], "F.Cu", "B.Cu");
    // One that is not on the board yet makes no hole in it.
    bench.scene.pad(pad(PadKind::Through, mm(0.0, 0.0), round(1.8), &all), [300.0, 10.0], Side::Front);
    Arc::make_mut(bench.scene.footprints.last_mut().unwrap()).is_placed = false;
    let holes =
        [(size(0.3, 0.3), true, 1), (size(1.0, 1.0), true, 2), (size(1.0, 1.0), false, 1), (size(1.0, 2.0), true, 1)];
    let holes = holes.map(|(size, is_plated, count)| HoleFigures { size, is_plated, count });
    assert_eq!(told(&bench).holes, holes);
}

#[test]
fn t_btool_03_the_length_of_a_net_is_that_of_its_tracks_and_vias() {
    let mut bench = small();
    bench.scene.board.copper_layers = 4;
    bench.scene.track_of("SDA", "F.Cu", mm(5.0, 5.0), mm(8.0, 9.0));
    bench.scene.track_of("SDA", "B.Cu", mm(8.0, 9.0), mm(18.0, 9.0));
    bench.scene.via_of("SDA", [8.0, 9.0], "F.Cu", "B.Cu");
    bench.scene.via_of("GND", [12.0, 5.0], "F.Cu", "In1.Cu");
    bench.scene.area_of("GND", &["In1.Cu"], &rectangle([0.0, 0.0], [60.0, 40.0]));
    Arc::make_mut(&mut bench.scene.board.tracks[1]).width = long(0.15);
    bench.component("R1", [3.0, 1.5], [5.0, 5.0]);
    let told = told(&bench);
    assert_eq!((told.tracks.count, told.tracks.length, told.tracks.finest), (2, long(15.0), Some(long(0.15))));
    assert_eq!(told.vias, 2);
    let nets: Vec<_> = told.nets.iter().map(|net| (net.net.as_str(), net.pads, net.length, net.vias)).collect();
    // The second one leads through a third of the board, which is 1.6 mm thick.
    assert_eq!(nets, [("GND", 0, long(0.533333), 1), ("SDA", 1, long(16.6), 1)]);
    assert_eq!(told.nets.iter().map(|net| net.has_areas).collect::<Vec<_>>(), [true, false]);
}

#[test]
fn t_btool_03_what_costs_extra_is_named_with_its_date() {
    let reasons = |bench: &Bench| told(bench).extra_costs.reasons;
    let plain = told(&small()).extra_costs;
    assert_eq!((plain.as_of.as_str(), plain.reasons), ("2026-11-10", Vec::new()));
    assert!(plain.not_judged.contains("surface finish"), "{}", plain.not_judged);

    let of_size = |width, height| {
        let mut bench = small();
        bench.scene.edge(&rectangle([0.0, 0.0], [width, height]), &[]);
        reasons(&bench)
    };
    let special = "It is larger than 102 by 102 mm, and only up to there is a special price.";
    assert_eq!(of_size(102.0, 102.0), [""; 0]);
    assert_eq!(of_size(50.0, 102.5), [special]);
    assert_eq!(of_size(30.0, 50.0), ["One side is 3 cm or shorter."]);
    assert_eq!(of_size(600.0, 120.0), [special, "It is larger than 650 cm².", "It is 60 cm long or longer."]);

    let mut bench = small();
    bench.scene.via([5.0, 5.0], "F.Cu", "B.Cu");
    Arc::make_mut(&mut bench.scene.board.vias[0]).hole = long(0.2);
    assert_eq!(reasons(&bench), ["1 hole is smaller than 0.3 mm."]);

    let mut bench = small();
    bench.scene.track("F.Cu", [5.0, 5.0], [9.0, 5.0]);
    Arc::make_mut(&mut bench.scene.board.tracks[0]).width = long(0.08);
    assert_eq!(reasons(&bench), [""; 0]);
    bench.scene.board.copper_layers = 4;
    assert_eq!(reasons(&bench), ["Tracks or gaps are finer than 3.5 mil (0.089 mm) on a board with 4 layers."]);

    let mut bench = small();
    bench.scene.board.copper_thickness = CopperThickness { outer: long(0.07), ..CopperThickness::USUAL };
    assert_eq!(reasons(&bench), ["Its copper is thicker than usual, which is 1 oz outside and 0.5 oz inside."]);

    let mut bench = small();
    bench.scene.edge(&rectangle([0.0, 0.0], [40.0, 40.0]), &[]);
    for index in 0..241 {
        bench.scene.via([2.0 + f64::from(index % 16) * 2.0, 2.0 + f64::from(index / 16) * 2.0], "F.Cu", "B.Cu");
    }
    assert_eq!(reasons(&bench), ["It has more than 150,000 holes per square metre."]);
}
