//! What is there already is respected.

use std::sync::Arc;

use allsmith_copper_geometry::testing::{mm, points, polygon, rectangle};
use allsmith_electronics_model::{
    Area, AreaId, AreaKind, BoardText, Bounds, CopperLayer, Forbidden, Keepout, Layer, LayerText, LooseId, MarkId,
    Shape, Side, TextPlace,
};
use allsmith_electronics_state::FootprintOwner;

use crate::{
    bench::{Bench, applied, placed_component, problems, room, suggested},
    pieces::{angle_shaped, courtyard, four_rows, on, small, two_pads, wired},
};

fn keepout(names: &[&str], low: [f64; 2], high: [f64; 2], forbids: Forbidden) -> Arc<Area> {
    Arc::new(Area {
        id: AreaId::new(),
        name: String::new(),
        layers: on(names),
        outline: points(&rectangle(low, high)),
        cutouts: Vec::new(),
        kind: AreaKind::Keepout { forbids },
    })
}

fn nothing() -> Forbidden {
    Forbidden { tracks: false, vias: false, pads: false, areas: false, components: false }
}

/// So many resistors in a chain that they need most of the room that is left.
fn chain(bench: &mut Bench, count: usize) {
    for index in 0..count {
        bench.component(&format!("R{index}"), &small(), &[&format!("N{index}"), &format!("N{}", index + 1)]);
    }
}

#[test]
fn t_place_01_components_keep_out_of_everything_that_is_in_the_way() {
    // A board with a slanted corner and a hole in the middle.
    let mut bench = Bench::new(40.0, 30.0);
    let corners = [[0.0, 0.0], [40.0, 0.0], [40.0, 20.0], [30.0, 30.0], [0.0, 30.0]];
    bench.scene.edge(&corners, &[&[[18.0, 12.0], [24.0, 12.0], [21.0, 18.0]]]);
    // One stands askew, one belongs to nobody.
    bench.placed("U1", &four_rows(32, 0.8), &[], mm(9.0, 9.0), 30);
    let loose = bench.placed("X1", &wired(), &[], mm(30.0, 8.0), 90);
    bench.change(loose, |placed| {
        placed.owner = FootprintOwner::Loose(LooseId::new());
    });
    let forbids = Forbidden { components: true, ..nothing() };
    bench.scene.board.areas.push(keepout(&["F.Cu"], [2.0, 22.0], [12.0, 28.0], forbids));
    let forbids = Forbidden { pads: true, ..nothing() };
    bench.scene.board.areas.push(keepout(&["F.Cu", "B.Cu"], [16.5, 2.0], [26.0, 8.0], forbids));
    bench.scene.track_of("FOREIGN", "F.Cu", mm(14.0, 20.0), mm(28.0, 26.0));
    bench.scene.track_of("FOREIGN", "B.Cu", mm(34.0, 2.0), mm(34.0, 20.0));
    bench.scene.via_of("FOREIGN", [36.0, 12.0], "F.Cu", "B.Cu");
    chain(&mut bench, 40);
    let state = bench.state();
    let suggestion = suggested(&state, None);
    assert_eq!(suggestion.without_room, []);
    assert_eq!(problems(&applied(&state, &suggestion)), Vec::<String>::new());
}

#[test]
fn t_place_01_pads_keep_off_copper_that_is_drawn_or_written() {
    let mut bench = Bench::new(10.0, 10.0);
    let place = TextPlace { at: mm(5.0, 5.0), hidden: false, ..small().reference_text.place };
    let text = LayerText { layer: Layer::Copper(CopperLayer::FRONT), text: "COPPER".into(), place };
    bench.scene.board.texts.push(Arc::new(BoardText { id: MarkId::new(), text }));
    bench.scene.drawing("F.Cu", polygon(&rectangle([6.0, 6.5], [9.0, 9.0])), 0.1, true);
    bench.scene.drawing("F.Cu", Shape::Lines { points: vec![mm(1.0, 1.0), mm(4.0, 3.5)] }, 0.2, false);
    chain(&mut bench, 6);
    let state = bench.state();
    let suggestion = suggested(&state, None);
    assert_eq!(suggestion.without_room, []);
    assert_eq!(problems(&applied(&state, &suggestion)), Vec::<String>::new());
}

#[test]
fn t_place_01_small_parts_use_the_room_behind_drilled_ones() {
    // Two resistors with wires fill the front. On the back, only their pads are in the way.
    let mut bench = Bench::new(14.0, 8.0);
    for (name, y) in [("R1", 2.0), ("R2", 6.0)] {
        bench.placed(name, &wired(), &["A", "B"], mm(7.0, y), 0);
    }
    let behind: Vec<_> = (3..7).map(|index| bench.component(&format!("R{index}"), &small(), &["A", "B"])).collect();
    for component in &behind {
        bench.change(*component, |placed| (placed.is_placed, placed.side) = (true, Side::Back));
    }
    let state = bench.state();
    let suggestion = suggested(&state, Some(&behind));
    assert_eq!(suggestion.without_room, []);
    assert_eq!(problems(&applied(&state, &suggestion)), Vec::<String>::new());
}

#[test]
fn t_place_01_a_routed_component_is_not_put_onto_foreign_tracks() {
    let mut bench = Bench::new(30.0, 20.0);
    let resistor = bench.placed("R1", &small(), &["A", "B"], mm(15.0, 10.0), 0);
    bench.placed("R2", &small(), &["A", "C"], mm(5.0, 10.0), 180);
    bench.placed("R3", &small(), &["B", "D"], mm(25.0, 10.0), 0);
    bench.scene.track_of("A", "F.Cu", mm(5.825, 10.0), mm(14.175, 10.0));
    bench.scene.track_of("B", "F.Cu", mm(15.825, 10.0), mm(24.175, 10.0));
    bench.scene.track_of("E", "F.Cu", mm(2.0, 12.0), mm(28.0, 13.0));
    let state = bench.state();
    let suggestion = suggested(&state, Some(&[resistor]));
    assert_eq!(suggestion.placements.len(), 1);
    assert_eq!(problems(&applied(&state, &suggestion)), Vec::<String>::new());
}

#[test]
fn t_place_01_others_use_the_corner_that_an_angle_leaves_free() {
    let mut bench = Bench::new(22.0, 22.0);
    let angle = bench.component("U1", &angle_shaped(), &["A", "B"]);
    let block = two_pads(8.0, [2.0, 2.0], [14.0, 14.0]);
    let filler = bench.component("U2", &block, &["A", "B"]);
    let state = bench.state();
    let suggestion = suggested(&state, None);
    assert_eq!(suggestion.without_room, []);
    let after = applied(&state, &suggestion);
    assert_eq!(problems(&after), Vec::<String>::new());
    let [angle, filler] = [angle, filler].map(|component| room(placed_component(&after, component)));
    assert!(angle.overlaps(&filler));
}

#[test]
fn t_place_01_pads_that_stick_out_of_their_courtyard_need_room_too() {
    let mut bench = Bench::new(20.0, 6.0);
    // Pads from -4.5 to 4.5 mm, a courtyard from -3 to 3 mm.
    let wide = two_pads(8.0, [1.0, 3.0], [6.0, 4.0]);
    for index in 0..2 {
        bench.component(&format!("R{index}"), &wide, &[&format!("A{index}"), &format!("B{index}")]);
    }
    let state = bench.state();
    let suggestion = suggested(&state, None);
    assert_eq!(suggestion.without_room, []);
    assert_eq!(problems(&applied(&state, &suggestion)), Vec::<String>::new());
}

/// As the antenna of a radio module does.
#[test]
fn t_place_01_the_keep_out_of_a_footprint_belongs_to_it() {
    let mut bench = Bench::new(30.0, 30.0);
    let mut module = two_pads(6.0, [1.0, 1.0], [10.0, 6.0]);
    module.keepouts.push(Keepout {
        layers: on(&["F.Cu", "B.Cu"]),
        outline: points(&rectangle([-10.0, 3.0], [10.0, 9.0])),
        forbids: Forbidden { components: true, ..nothing() },
    });
    module.drawings = vec![courtyard([10.0, 6.0])];
    let module = bench.component("U1", &module, &["N0", "N9"]);
    chain(&mut bench, 40);
    let state = bench.state();
    let suggestion = suggested(&state, None);
    assert_eq!(suggestion.without_room, []);
    let after = applied(&state, &suggestion);
    let frame = placed_component(&after, module).frame();
    let kept = Bounds::of([mm(-10.0, 3.0), mm(10.0, 9.0)].map(|corner| frame.point(corner))).unwrap();
    for placed in after.footprints.iter().filter(|placed| placed.reference.starts_with('R')) {
        let own = placed.drawings().filter(|(layer, _)| *layer == Layer::Courtyard(Side::Front));
        let own = own.filter_map(|(_, patches)| Bounds::around(&patches)).reduce(Bounds::and).unwrap();
        // The pen that draws the courtyard is 0.05 mm wide.
        assert!(!own.grown(-30_000).overlaps(&kept), "{} lies in front of the antenna", placed.reference);
    }
}
