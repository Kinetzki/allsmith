//! T-BODY-01: pins, feet, dots and colours.

use allsmith_electronics_model::{Angle, Footprint, LayerSet, Length, Pad, PadKind, Shape};
use allsmith_stand_in::{Block, SimpleBody};

use crate::support::{BODY, area, at, drawn, extent, part, path, plated, rectangle, shown, surface};

/// 4 by 5 mm, with these pads.
fn chip(pads: Vec<Pad>) -> Footprint {
    let drawings = drawn(BODY, [rectangle([-2_000, -2_500], [2_000, 2_500])]);
    Footprint { drawings, pads, ..part("Package_SO", "Part") }
}

fn legs(pads: Vec<Pad>) -> Vec<Block> {
    shown(&chip(pads)).legs
}

#[test]
fn t_body_01_a_pin_stands_in_every_hole_that_it_is_soldered_in() {
    let slot = Pad { angle: Angle::from_degrees(90), ..plated("2", [3_000, 0], [1_000, 2_000]) };
    let pins = legs(vec![plated("1", [-1_000, 500], [1_000, 1_000]), slot]);
    let expected = [[[-1_320, 180], [-680, 820]], [[2_180, -320], [3_820, 320]]];
    assert_eq!(pins.iter().map(|pin| extent(&pin.outline)).collect::<Vec<_>>(), expected);
    for pin in &pins {
        assert_eq!((pin.from, pin.to, pin.color), (-3.0, 0.3, [209, 209, 201]));
    }

    let screw = Pad { kind: PadKind::Hole, ..plated("", [0, 0], [3_000, 3_000]) };
    let vias = [[-500, 0], [500, 0]].map(|place| plated("9", place, [300, 300]));
    let shell = [[-4_000, 0], [4_000, 0]].map(|place| plated("S", place, [600, 1_200]));
    let cases = [
        ("a hole for a screw", vec![screw], 0),
        ("a plated hole without a number", vec![plated("", [0, 0], [1_000, 1_000])], 0),
        ("vias under a chip", vias.into(), 0),
        ("one narrow pin", vec![plated("1", [0, 0], [300, 300])], 1),
        ("two pins of a shell", shell.into(), 2),
    ];
    for (name, pads, count) in cases {
        assert_eq!(legs(pads).len(), count, "{name}");
    }
}

#[test]
fn t_body_01_feet_lie_on_the_pads_as_far_as_they_can_be_seen() {
    let cases = [
        // The body reaches from -2 to 2 mm.
        ("a lead", surface("1", [-2_800, 0], [1_600, 600]), Some([[-3_472, -252], [-2_128, 252]])),
        ("metal on the side", surface("1", [-1_900, 0], [800, 250]), Some([[-2_015, -105], [-1_564, 105]])),
        ("metal under the body", surface("9", [0, 0], [3_000, 4_000]), None),
        ("solder paste without copper", surface("", [-2_800, 0], [1_600, 600]), None),
        (
            "copper on the back",
            Pad { layers: LayerSet::from_names(["B.Cu"]).unwrap(), ..surface("1", [-2_800, 0], [1_600, 600]) },
            None,
        ),
        (
            "a contact of a plug-in card",
            Pad { kind: PadKind::Contact, ..surface("1", [-2_800, 0], [1_600, 600]) },
            None,
        ),
    ];
    for (name, pad, expected) in cases {
        let feet = legs(vec![pad]);
        assert_eq!(feet.first().map(|foot| extent(&foot.outline)), expected, "{name}");
        assert!(feet.iter().all(|foot| (foot.from, foot.to, foot.color) == (0.0, 0.2, [209, 209, 201])), "{name}");
    }

    let turned = Pad { angle: Angle::from_degrees(90), ..surface("1", [-2_800, 0], [600, 1_600]) };
    assert_eq!(extent(&legs(vec![turned])[0].outline), [[-3_472, -252], [-2_128, 252]]);
    // The feet of a low part are lower.
    let low = Footprint { height: Some(Length::from_um(400)), ..chip(vec![surface("1", [-2_800, 0], [1_600, 600])]) };
    assert_eq!(shown(&low).legs[0].to, 0.1);
}

/// Three of them, with the first in this place.
fn pads(first: &str, place: [i64; 2]) -> Vec<Pad> {
    vec![surface(first, place, [400, 400]), surface("3", [0, 0], [400, 400]), surface("4", [500, 0], [400, 400])]
}

/// Its place and its radius, in micrometres.
fn dot(footprint: &Footprint) -> Option<[i64; 3]> {
    let SimpleBody { block, dot, .. } = shown(footprint);
    dot.map(|dot| {
        assert_ne!(dot.color, block.color);
        let [x, y] = dot.circle.center;
        [x, y, dot.circle.radius].map(|length| (length * 1e3).round() as i64)
    })
}

#[test]
fn t_body_01_a_flat_chip_has_a_dot_in_the_corner_of_its_first_pad() {
    // 0.8 mm from both sides, 0.18 mm in radius.
    let corners = [
        ([-1_500, 2_000], [-1_200, 1_700, 180]),
        ([1_500, 2_000], [1_200, 1_700, 180]),
        ([1_500, -2_000], [1_200, -1_700, 180]),
        ([-1_500, -2_000], [-1_200, -1_700, 180]),
    ];
    for (place, expected) in corners {
        for first in ["1", "A1"] {
            assert_eq!(dot(&chip(pads(first, place))), Some(expected), "{first} at {place:?}");
        }
    }

    let first = || pads("1", [-1_500, 2_000]);
    let tips = path(&[[0, -2_500], [2_000, 0], [0, 2_500], [-2_000, 0], [0, -2_500]]);
    let pointed = Footprint { drawings: drawn(BODY, [tips]), ..chip(first()) };
    let cases = [
        ("without a first pad", chip(pads("K", [-1_500, 2_000]))),
        ("with two pads", chip(first().split_off(1))),
        ("too high", Footprint { height: Some(Length::from_um(2_100)), ..chip(first()) }),
        ("so pointed that the corner is empty", pointed),
    ];
    for (name, footprint) in cases {
        assert_eq!(dot(&footprint), None, "{name}");
    }
}

#[test]
fn t_body_01_a_dot_takes_the_place_of_the_corner_that_is_cut_off_as_a_mark() {
    let marked = |corners: &[[i64; 2]], pads| {
        let outline = Shape::Polygon { points: corners.iter().copied().map(at).collect() };
        Footprint { drawings: drawn(BODY, [outline]), ..chip(pads) }
    };
    // This much of the upper left corner is missing.
    let cut = |across: i64, down: i64| {
        [[-2_000, -2_500], [2_000, -2_500], [2_000, 2_500], [across - 2_000, 2_500], [-2_000, 2_500 - down]]
    };
    for [left, up] in [[1, 1], [-1, 1], [-1, -1], [1, -1]] {
        let corners = cut(1_000, 1_000).map(|[x, y]| [x * left, y * up]);
        let chip = marked(&corners, pads("1", [-1_500 * left, 2_000 * up]));
        assert_eq!(dot(&chip), Some([-1_200 * left, 1_700 * up, 180]), "{left}, {up}");
        assert_eq!(area(&shown(&chip).block.outline), 20.0, "{left}, {up}");
    }

    let first = || pads("1", [-1_500, 2_000]);
    let two = [[-2_000, -2_500], [2_000, -2_500], [2_000, 1_500], [1_000, 2_500], [-1_000, 2_500], [-2_000, 1_500]];
    let dent = [[-2_000, -2_500], [2_000, -2_500], [2_000, 2_500], [1_000, 2_500], [1_000, 1_000], [0, 0], [-2_000, 0]];
    let high = Footprint { height: Some(Length::from_um(2_100)), ..marked(&cut(1_000, 1_000), first()) };
    let place = Some([-1_200, 1_700, 180]);
    let cases = [
        ("the first pad in the middle of a side", marked(&cut(1_000, 1_000), pads("1", [0, 2_000])), 20.0, place),
        ("no room for the dot without the corner", marked(&cut(2_000, 2_000), first()), 20.0, place),
        ("a part that is too high for a dot", high, 19.5, None),
        ("two corners", marked(&two, first()), 19.0, place),
        ("not at 45 degrees", marked(&cut(1_000, 1_200), first()), 19.4, place),
        ("a corner of a dent", marked(&dent, pads("1", [-1_500, -2_000])), 13.0, Some([-1_200, -1_700, 180])),
    ];
    for (name, footprint, size, place) in cases {
        assert_eq!(dot(&footprint), place, "{name}");
        let outline = shown(&footprint).block.outline;
        assert!((area(&outline) - size).abs() < 1e-6, "{name}: {}", area(&outline));
    }
}

#[test]
fn t_body_01_the_colour_of_a_block_is_that_of_its_kind() {
    let color = |library| shown(&part(library, "Part")).block.color;
    let [black, light, green] = ["Package_SO", "Connector_JST", "TerminalBlock_Phoenix"].map(color);
    assert!(black.iter().all(|part| *part < 50) && light.iter().all(|part| *part > 190), "{black:?}, {light:?}");
    assert!(green[1] > 100 && green[0].max(green[2]) < 70, "{green:?}");
    assert_eq!(["Resistor_SMD", "Connector", "TerminalBlock", ""].map(color), [black, light, green, black]);
    let own = Footprint { source: None, ..part("Connector_JST", "Part") };
    assert_eq!(shown(&own).block.color, black);
}
