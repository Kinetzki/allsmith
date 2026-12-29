//! A plate has the colours of a finished board.

use allsmith_board_solid::BoardSolid;
use allsmith_board_surface::colors;
use allsmith_electronics_model::{Pad, PadKind, Side};
use allsmith_electronics_state::PlacedFootprint;
use allsmith_sketch_outline::Region;

use crate::{
    samples::{Hole, footprint},
    support::{Bench, placed, rectangle},
};

/// 20 by 20 mm with a cut-out, and these holes with or without copper on their walls.
fn bench(holes: &[(Hole, PadKind)]) -> Bench {
    let mut drilled = footprint(&holes.iter().map(|(hole, _)| *hole).collect::<Vec<_>>());
    drilled.pads.iter_mut().zip(holes).for_each(|(pad, (_, kind))| *pad = Pad { kind: *kind, ..pad.clone() });
    let outline = Region::new(&rectangle([0.0, 0.0], [20.0, 20.0]), &[rectangle([8.0, 8.0], [12.0, 12.0])]);
    Bench::new(outline, [PlacedFootprint { side: Side::Front, ..placed(drilled, 0.0, 0.0) }])
}

/// That of each face, in the order of the faces.
fn colors_of(board: &BoardSolid) -> Vec<[u8; 3]> {
    let shape = &board.plate.solid.shape;
    let runs = shape.colors().iter().map(|run| run.triangles * 3);
    assert!(runs.eq(shape.mesh().faces.iter().map(|face| face.count)), "each face has one colour");
    shape.colors().iter().map(|run| run.color).collect()
}

const ROUND: Hole = ([4.0, 4.0], [1.0, 1.0], 0);
const OTHER: Hole = ([16.0, 4.0], [1.0, 1.0], 0);
const SLOT: Hole = ([5.0, 15.0], [3.0, 1.0], 30);

#[test]
fn t_solid_07_a_plate_is_green_with_a_brown_edge_and_gold_in_plated_holes() {
    let board = bench(&[(ROUND, PadKind::Through), (OTHER, PadKind::Hole), (SLOT, PadKind::Through)]).solid();
    // Underside and top, the edge, the cut-out, and the holes in the order of the pads.
    let mut expected = vec![colors::GREEN; 2];
    expected.extend([colors::BOARD; 4 + 4]);
    expected.push(colors::BARE_COPPER);
    expected.push(colors::BOARD);
    expected.extend([colors::BARE_COPPER; 4]);
    assert_eq!(colors_of(&board), expected);
}

#[test]
fn t_solid_07_a_hole_is_plated_when_one_of_its_pads_is() {
    for kinds in [[PadKind::Hole, PadKind::Through], [PadKind::Through, PadKind::Hole]] {
        let board = bench(&kinds.map(|kind| (ROUND, kind))).solid();
        assert_eq!(colors_of(&board)[2 + 4 + 4..], [colors::BARE_COPPER], "{kinds:?}");
    }
}

#[test]
fn t_solid_07_the_solid_does_not_depend_on_its_colours() {
    let [plated, plain] = [PadKind::Through, PadKind::Hole].map(|kind| bench(&[(ROUND, kind), (SLOT, kind)]));
    let plain = Bench { board: plated.board, outline: plated.outline.clone(), ..plain };
    let owner = plated.footprints[0].owner;
    let placed = PlacedFootprint { owner, ..PlacedFootprint::clone(&plain.footprints[0]) };
    let plain = Bench { footprints: vec![placed.into()], ..plain };
    let before = plain.solid();
    let after = Bench { footprints: plated.footprints.clone(), ..plain };
    let after = after.solid_after(Some(&before));
    assert_ne!(colors_of(&before), colors_of(&after), "the wall has got copper");
    assert_eq!(before.plate.solid.state, after.plate.solid.state, "the kernel builds the same");
    assert_eq!(before.plate.topology, after.plate.topology);
    assert_eq!(before.plate.solid.shape.mesh(), after.plate.solid.shape.mesh());
}
