use std::sync::Arc;

use allsmith_copper_geometry::Copper;
use allsmith_electronics_model::{Angle, Board, BoardId, Layer, LayerSet, Pad, PadKind, PadShape, Point, Side};

use allsmith_copper_geometry::testing::{footprint, layers, mm, pad, placed, size};

/// Where KiCad 10.0.8 puts a pad: its middle and the corners of its copper, in nanometres with y upwards.
struct Expected {
    at: [i64; 2],
    corners: [[i64; 2]; 4],
}

const fn expected(at: [i64; 2], corners: [[i64; 2]; 4]) -> Expected {
    Expected { at, corners }
}

/// Printed by pcbnew, which was given the same three pads, flipped them (`FOOTPRINT::Flip`, top to bottom, as its
/// editor does) and then set the angle.
const PLACES: [(Side, i32, [Expected; 3]); 4] = [
    (
        Side::Front,
        0,
        [
            expected(
                [98_000_000, 49_000_000],
                [
                    [97_400_000, 48_700_000],
                    [98_600_000, 48_700_000],
                    [98_600_000, 49_300_000],
                    [97_400_000, 49_300_000],
                ],
            ),
            expected(
                [101_500_000, 50_500_000],
                [
                    [100_966_987, 50_423_205],
                    [101_833_013, 50_923_205],
                    [102_033_013, 50_576_795],
                    [101_166_987, 50_076_795],
                ],
            ),
            expected(
                [100_000_000, 52_000_000],
                [
                    [99_500_000, 51_500_000],
                    [99_500_000, 53_100_000],
                    [100_300_000, 53_100_000],
                    [100_300_000, 51_500_000],
                ],
            ),
        ],
    ),
    (
        Side::Back,
        0,
        [
            expected(
                [98_000_000, 51_000_000],
                [
                    [97_400_000, 51_300_000],
                    [98_600_000, 51_300_000],
                    [98_600_000, 50_700_000],
                    [97_400_000, 50_700_000],
                ],
            ),
            expected(
                [101_500_000, 49_500_000],
                [
                    [101_166_987, 49_923_205],
                    [102_033_013, 49_423_205],
                    [101_833_013, 49_076_795],
                    [100_966_987, 49_576_795],
                ],
            ),
            expected(
                [100_000_000, 48_000_000],
                [
                    [100_300_000, 48_500_000],
                    [100_300_000, 46_900_000],
                    [99_500_000, 46_900_000],
                    [99_500_000, 48_500_000],
                ],
            ),
        ],
    ),
    (
        Side::Back,
        90,
        [
            expected(
                [99_000_000, 48_000_000],
                [
                    [98_700_000, 47_400_000],
                    [98_700_000, 48_600_000],
                    [99_300_000, 48_600_000],
                    [99_300_000, 47_400_000],
                ],
            ),
            expected(
                [100_500_000, 51_500_000],
                [
                    [100_076_795, 51_166_987],
                    [100_576_795, 52_033_013],
                    [100_923_205, 51_833_013],
                    [100_423_205, 50_966_987],
                ],
            ),
            expected(
                [102_000_000, 50_000_000],
                [
                    [101_500_000, 50_300_000],
                    [103_100_000, 50_300_000],
                    [103_100_000, 49_500_000],
                    [101_500_000, 49_500_000],
                ],
            ),
        ],
    ),
    (
        Side::Back,
        45,
        [
            expected(
                [97_878_680, 49_292_893],
                [
                    [97_242_284, 49_080_761],
                    [98_090_812, 49_929_289],
                    [98_515_076, 49_505_025],
                    [97_666_548, 48_656_497],
                ],
            ),
            expected(
                [101_414_214, 50_707_107],
                [
                    [100_879_487, 50_770_883],
                    [101_845_413, 51_029_702],
                    [101_948_941, 50_643_331],
                    [100_983_015, 50_384_512],
                ],
            ),
            expected(
                [101_414_214, 48_585_786],
                [
                    [101_272_792, 49_151_471],
                    [102_404_163, 48_020_100],
                    [101_838_478, 47_454_415],
                    [100_707_107, 48_585_786],
                ],
            ),
        ],
    ),
];

/// Seen from the front: two pads for solder paste, one of them turned, and a plated hole that is not in the middle
/// of its copper.
fn three_pads() -> Vec<Pad> {
    let surface =
        |at, shape| pad(PadKind::Surface, at, PadShape::Rectangle { size: shape }, &["F.Cu", "F.Mask", "F.Paste"]);
    let hole = PadShape::Rectangle { size: size(1.6, 0.8) };
    vec![
        surface(mm(-2.0, -1.0), size(1.2, 0.6)),
        Pad { angle: Angle::from_degrees(30), ..surface(mm(1.5, 0.5), size(1.0, 0.4)) },
        Pad {
            angle: Angle::from_degrees(90),
            offset: mm(0.3, 0.1),
            hole: Some(size(0.3, 0.3)),
            ..pad(PadKind::Through, mm(0.0, 2.0), hole, &["*.Cu", "*.Mask"])
        },
    ]
}

fn is_same(found: Point, [x, y]: [i64; 2]) -> bool {
    (found.x - x).abs() <= 1 && (found.y - y).abs() <= 1
}

#[test]
fn t_copper_02_pads_lie_where_kicad_puts_them() {
    for (side, angle, expected) in &PLACES {
        let placed = placed(footprint(three_pads()), mm(100.0, 50.0), *angle, *side);
        for (pad, expected) in placed.pads().zip(expected) {
            let name = format!("{side:?}, {angle} degrees, pad at {:?}", pad.pad.at);
            assert!(is_same(pad.at, expected.at), "{name}: {:?}", pad.at);
            let [copper] = &pad.copper[..] else { panic!("{name}: one rectangle") };
            assert_eq!((copper.core.len(), copper.radius), (4, 0), "{name}");
            for corner in expected.corners {
                assert!(copper.core.iter().any(|found| is_same(*found, corner)), "{name}: {corner:?} in {copper:?}");
            }
        }
    }
}

#[test]
fn t_copper_02_the_copper_of_flipped_pads_is_on_the_back() {
    for (side, angle, _) in &PLACES {
        let placed = Arc::new(placed(footprint(three_pads()), mm(100.0, 50.0), *angle, *side));
        let copper = Copper::new(&Board::new(BoardId::new(), "Main", None), &[Arc::clone(&placed)]);
        let own = LayerSet::from_iter([Layer::Copper(side.copper())]);
        let layers = [own, own, layers(&["F.Cu", "B.Cu"])];
        let expected: Vec<_> = placed.pads().zip(layers).map(|(pad, layers)| (pad.item, layers, pad.copper)).collect();
        let found = copper.shapes().iter().map(|shape| (shape.item, shape.layers, shape.patches.clone()));
        assert_eq!(found.collect::<Vec<_>>(), expected, "{side:?}, {angle} degrees");
    }
}
