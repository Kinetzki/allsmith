//! T-SOLID-03: which components without a 3D shape have a body, where it stands, and what the kernel builds of it.

use std::sync::Arc;

use allsmith_board_solid::{Height, HeightOrigin, Reason, StandIn};
use allsmith_electronics_model::{
    Angle, Footprint, Layer, LayerDrawing, Length, Point, Presence, Shape, Side,
    testing::{chip, header},
};
use allsmith_electronics_state::PlacedFootprint;

use crate::support::{Bench, extent, model, placed, topology};

/// The front side of the board lies at 1,600 µm.
const FRONT: i64 = 1_600;

fn drawn(layer: Layer, shape: Shape) -> LayerDrawing {
    LayerDrawing { layer, shape, width: Length::from_um(120), filled: false }
}

fn with(drawings: Vec<LayerDrawing>) -> Footprint {
    Footprint { drawings, ..chip("Chip") }
}

fn rectangle(from: [i64; 2], to: [i64; 2]) -> Shape {
    Shape::Rectangle { from: Point::um(from[0], from[1]), to: Point::um(to[0], to[1]) }
}

/// Two corners in micrometres.
type Corners = [[i64; 2]; 2];

#[test]
fn t_solid_03_a_block_covers_what_is_known_of_the_component() {
    let body = Layer::Body(Side::Front);
    let courtyard = Layer::Courtyard(Side::Front);
    let around = || drawn(courtyard, rectangle([-2_000, -1_500], [2_000, 1_500]));
    let level = Shape::Lines { points: vec![Point::um(-1_000, 0), Point::um(1_000, 0)] };
    let circle = Shape::Circle { center: Point::um(1_000, 0), radius: Length::from_um(2_000) };
    // Each stands at 10, 20 mm.
    let cases: [(&str, Footprint, Corners, Option<i64>); 8] = [
        ("body drawn", chip("Chip"), [[9_200, 19_588], [10_800, 20_412]], Some(450)),
        (
            "body beside the middle",
            with(vec![around(), drawn(body, rectangle([500, -1_000], [3_500, 1_000]))]),
            [[10_500, 19_000], [13_500, 21_000]],
            Some(450),
        ),
        // It is drawn with straight pieces, up to 5 µm inside of the circle.
        ("round body", with(vec![drawn(body, circle), around()]), [[9_000, 18_005], [13_000, 21_995]], Some(450)),
        (
            "only a line for a body",
            with(vec![drawn(body, level), around()]),
            [[8_000, 18_500], [12_000, 21_500]],
            Some(450),
        ),
        ("only a courtyard", header("Pins"), [[8_200, 16_950], [11_800, 23_050]], None),
        ("only pads", Footprint { drawings: Vec::new(), ..header("Pins") }, [[9_150, 17_880], [10_850, 22_120]], None),
        (
            "only pads and a print",
            Footprint {
                drawings: vec![drawn(Layer::Print(Side::Front), rectangle([-9_000, -9_000], [9_000, 9_000]))],
                ..header("Pins")
            },
            [[9_150, 17_880], [10_850, 22_120]],
            None,
        ),
        (
            "nothing",
            Footprint { drawings: Vec::new(), pads: Vec::new(), ..header("Pins") },
            [[9_500, 19_500], [10_500, 20_500]],
            None,
        ),
    ];
    for (name, footprint, [low, high], height) in cases {
        let board = Bench::with([placed(footprint, 10.0, 20.0)]).solid();
        let component = &board.components[0];
        let origin = if height.is_some() { HeightOrigin::Entered } else { HeightOrigin::Unknown };
        let height = height.unwrap_or(1_000);
        let expected = [[low[0], low[1], FRONT], [high[0], high[1], FRONT + height]];
        assert_eq!(extent(component.boxes()), expected, "{name}");
        let stand_in = StandIn { reason: Reason::NoShape, height: Height { length: Length::from_um(height), origin } };
        assert_eq!(component.stand_in, Some(stand_in), "{name}");
    }
}

#[test]
fn t_solid_03_a_block_turns_with_its_component_and_hangs_under_the_board_on_the_back() {
    // 4 by 2 mm, to the right of the footprint's origin and above it.
    let footprint = with(vec![drawn(Layer::Body(Side::Front), rectangle([0, 0], [4_000, 2_000]))]);
    let cases = [
        (Side::Front, 0, [[10_000, 20_000], [14_000, 22_000]]),
        (Side::Front, 90, [[8_000, 20_000], [10_000, 24_000]]),
        (Side::Front, 180, [[6_000, 18_000], [10_000, 20_000]]),
        (Side::Back, 0, [[10_000, 18_000], [14_000, 20_000]]),
        (Side::Back, 90, [[10_000, 20_000], [12_000, 24_000]]),
        (Side::Back, 270, [[8_000, 16_000], [10_000, 20_000]]),
    ];
    for (side, degrees, [low, high]) in cases {
        let angle = Angle::from_degrees(degrees);
        let board = Bench::with([PlacedFootprint { side, angle, ..placed(footprint.clone(), 10.0, 20.0) }]).solid();
        let (bottom, top) = if side == Side::Front { (FRONT, FRONT + 450) } else { (-450, 0) };
        let expected = [[low[0], low[1], bottom], [high[0], high[1], top]];
        assert_eq!(extent(board.components[0].boxes()), expected, "{side:?}, {degrees}°");
    }
}

/// The holes of a screw, a logo and a mark for the assembly machine are footprints, too.
#[test]
fn t_solid_03_only_components_have_a_body() {
    let (height, flat) = (Some(Length::from_um(2_000)), Some(Length::ZERO));
    let listed = |in_bill, in_placement| Presence { in_bill, in_placement, ..Presence::default() };
    let cases = [
        ("in both lists", listed(true, true), None, true),
        ("in the bill", listed(true, false), None, true),
        ("in the placement list", listed(false, true), None, true),
        ("with a height", listed(false, false), height, true),
        ("a hole for a screw", listed(false, false), None, false),
        ("a coil that is drawn in copper", listed(true, true), flat, false),
    ];
    for (name, presence, height, has_body) in cases {
        let footprint = || Footprint { height, ..header("Pins") };
        let component = PlacedFootprint { presence, ..placed(footprint(), 10.0, 10.0) };
        assert_eq!(Bench::with([component.clone()]).solid().components.len(), usize::from(has_body), "{name}");
        let empty = PlacedFootprint { is_fitted: false, ..component.clone() };
        let beside = PlacedFootprint { is_placed: false, ..component };
        assert_eq!(Bench::with([empty, beside]).solid().components.len(), 0, "{name}");
    }
    // Whoever gives a footprint a 3D shape wants to see it, but until then nothing stands there.
    let shaped = Footprint { models: vec![model("Screw.step")], height: flat, ..header("Pins") };
    let shaped = PlacedFootprint { presence: listed(false, false), ..placed(shaped, 10.0, 10.0) };
    let board = Bench::with([shaped]).solid();
    let height = Height { length: Length::ZERO, origin: HeightOrigin::Entered };
    assert_eq!(board.components[0].stand_in, Some(StandIn { reason: Reason::Loading, height }));
    assert_eq!((board.components[0].bodies().len(), board.components[0].boxes().len()), (0, 0));
}

#[test]
fn components_that_look_the_same_are_one_solid() {
    let turned = PlacedFootprint { angle: Angle::from_degrees(90), ..placed(chip("Chip"), 20.0, 10.0) };
    let taller = Footprint { height: Some(Length::from_um(500)), ..chip("Chip") };
    let bench = Bench::with([placed(chip("Chip"), 10.0, 10.0), turned, placed(taller, 30.0, 10.0)]);
    let board = bench.solid();
    let [first, second, third] = [0, 1, 2].map(|index| &board.components[index].bodies()[0].solid);
    assert!(Arc::ptr_eq(first, second) && first.state != third.state);
}

#[test]
fn the_kernel_builds_the_block_that_is_shown() {
    let bench = Bench::with([placed(chip("Chip"), 10.0, 10.0)]);
    let board = bench.solid();
    let state = board.components[0].bodies()[0].solid.state;
    board.restore(&[state], &bench.shapes).unwrap();
    let built = &topology(&*bench.worker, state).bodies[0];
    let corners = [built.bounds_min, built.bounds_max].map(|corner| corner.map(|mm| (mm * 1e6).round() as i64));
    assert_eq!(corners, [[-800_000, -412_000, 0], [800_000, 412_000, 450_000]]);
    assert!((built.volume - 1.6 * 0.824 * 0.45).abs() < 1e-9, "{}", built.volume);
}
