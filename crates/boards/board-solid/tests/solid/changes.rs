//! T-SOLID-06: what a change leaves alone is neither worked out nor built again.

use std::sync::Arc;

use allsmith_board_solid::BoardSolid;
use allsmith_electronics_model::{
    Angle, Footprint, Side,
    testing::{chip, header},
};
use allsmith_electronics_state::PlacedFootprint;
use allsmith_kernel_proto::StateId;
use allsmith_sketch_outline::Region;

use crate::{
    support::{Bench, component, length, model, placed, point, rectangle},
    worker::Made,
};

/// A component with a 3D shape, two chips and a header, whose pins go through the plate.
fn bench() -> Bench {
    let shaped = Footprint { models: vec![model("Block.step")], ..chip("Shaped") };
    let bench = Bench::with([
        placed(shaped, 10.0, 10.0),
        placed(chip("Chip"), 20.0, 10.0),
        placed(chip("Chip"), 30.0, 10.0),
        placed(header("Pins"), 40.0, 10.0),
    ]);
    bench.files.add("Block.step", bench.block([2.0, 1.0, 0.5]));
    assert_eq!(bench.load_all(), 1);
    bench
}

/// Everything that comparing, exporting and drawing the board can ask for.
fn states(board: &BoardSolid) -> Vec<StateId> {
    let bodies = board.components.iter().flat_map(|component| component.bodies().iter().chain(component.boxes()));
    std::iter::once(board.plate.solid.state).chain(bodies.map(|body| body.solid.state)).collect()
}

fn restore(bench: &Bench, board: &BoardSolid) -> Vec<Made> {
    bench.worker.made();
    board.restore(&states(board), &bench.shapes).unwrap();
    bench.worker.made()
}

#[test]
fn t_solid_06_only_the_component_that_is_moved_moves() {
    let mut bench = bench();
    let before = bench.solid();
    // The plate, a chip, the header and the box around the 3D shape, each from a sketch and an extrusion.
    assert_eq!(restore(&bench, &before), [Made::Solid; 4 * 2]);
    let start = bench.footprints.clone();
    for index in 0..3 {
        let place = |x, y| PlacedFootprint { at: point(x, y), ..PlacedFootprint::clone(&start[index]) };
        let moves = [
            ("moved", place(50.0, 60.0)),
            ("turned", PlacedFootprint { angle: Angle::from_degrees(45), ..PlacedFootprint::clone(&start[index]) }),
            ("flipped", PlacedFootprint { side: Side::Back, ..PlacedFootprint::clone(&start[index]) }),
        ];
        for (name, moved) in moves {
            bench.footprints = start.clone();
            bench.footprints[index] = Arc::new(moved);
            let after = bench.solid_after(Some(&before));
            assert!(Arc::ptr_eq(&after.plate, &before.plate), "{name}: {index}");
            for (other, (now, then)) in after.components.iter().zip(&before.components).enumerate() {
                assert_eq!(Arc::ptr_eq(now, then), other != index, "{name}: {index}, {other}");
            }
            let (now, then) = (&after.components[index].bodies()[0], &before.components[index].bodies()[0]);
            assert!(Arc::ptr_eq(&now.solid, &then.solid) && now.transform != then.transform, "{name}: {index}");
            assert_eq!(restore(&bench, &after), [], "{name}: {index}");
        }
    }
}

#[test]
fn t_solid_06_holes_that_move_only_change_the_plate() {
    let mut bench = bench();
    let before = bench.solid();
    restore(&bench, &before);
    bench.footprints[3] = Arc::new(PlacedFootprint { at: point(50.0, 60.0), ..(*bench.footprints[3]).clone() });
    let after = bench.solid_after(Some(&before));
    assert_ne!(after.plate.solid.state, before.plate.solid.state);
    assert_eq!(restore(&bench, &after), [Made::Solid; 2]);
    for index in 0..3 {
        assert!(Arc::ptr_eq(&after.components[index], &before.components[index]), "{index}");
    }
}

#[test]
fn t_solid_06_nothing_changes_without_a_change() {
    let mut bench = bench();
    let before = bench.solid();
    // The same contents in new places of memory, as after opening a project.
    bench.footprints = bench.footprints.iter().map(|placed| Arc::new(PlacedFootprint::clone(placed))).collect();
    let after = bench.solid_after(Some(&before));
    assert!(Arc::ptr_eq(&after.plate, &before.plate));
    assert!(after.components.iter().zip(&before.components).all(|(now, then)| Arc::ptr_eq(now, then)));
}

#[test]
fn the_plate_follows_outline_and_thickness() {
    let mut bench = bench();
    let before = bench.solid();
    bench.outline = Region::new(&rectangle([0.0, 0.0], [100.0, 90.0]), &[]);
    let smaller = bench.solid_after(Some(&before));
    assert_ne!(smaller.plate.solid.state, before.plate.solid.state);
    assert!(smaller.components.iter().zip(&before.components).all(|(now, then)| Arc::ptr_eq(now, then)));

    bench.thickness = length(1.0);
    let thinner = bench.solid_after(Some(&smaller));
    assert_ne!(thinner.plate.solid.state, smaller.plate.solid.state);
    for placed in &bench.footprints {
        let [now, then] = [&thinner, &smaller].map(|board| component(board, placed).bodies()[0].transform);
        assert!((now.translation[2] - then.translation[2] + 0.6).abs() < 1e-12);
    }
}
