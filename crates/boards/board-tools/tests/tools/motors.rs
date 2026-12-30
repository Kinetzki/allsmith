//! A board with four motor channels, numbered at will. Each is a driver with two transistors and what hangs on them.

use std::{ops::Range, sync::Arc};

use allsmith_copper_geometry::testing::{footprint, long, mm, placed, rectangle, size, surface_pad};
use allsmith_electronics_model::{
    Angle, AreaJoin, AreaKind, Footprint, Layer, LayerDrawing, Pad, PadShape, Point, Shape, Side,
};
use allsmith_electronics_state::PlacedFootprint;

use crate::bench::Bench;

/// Of each channel its components in the order of `ROLES`. Only the first one is finished.
pub const CHANNELS: [[&str; 12]; 4] = [
    ["U5", "Q5", "Q1", "R6", "R12", "R1", "R7", "C5", "C10", "C15", "C2", "J3"],
    ["U4", "Q6", "Q2", "R13", "R2", "R8", "R14", "C7", "C12", "C17", "C4", "J1"],
    ["U3", "Q7", "Q3", "R3", "R9", "R15", "R4", "C9", "C14", "C1", "C6", "J4"],
    ["U2", "Q8", "Q4", "R10", "R16", "R5", "R11", "C11", "C16", "C3", "C8", "J2"],
];
/// Two that are wired in the same way.
pub const SHUNTS: Range<usize> = 5..7;
/// Two that are not even tied to their channel.
pub const SUPPLY: Range<usize> = 8..10;
/// It sends a signal to each driver.
pub const PROCESSOR: &str = "U1";
/// Wired like those of the supply, but it belongs to no channel.
pub const INPUT: &str = "C13";

/// Where the drivers stand, how they are turned, and on which side.
pub const DRIVERS: [([f64; 2], i32, Side); 4] = [
    ([15.0, 88.0], 0, Side::Front),
    ([60.0, 20.0], 90, Side::Front),
    ([60.0, 80.0], 0, Side::Back),
    ([40.0, 60.0], 180, Side::Front),
];

/// A footprint with its origin in the middle of its courtyard.
#[derive(Clone, Copy)]
struct Kind {
    pads: &'static [[f64; 2]],
    size_of_pads: [f64; 2],
    /// From the middle to the right and up.
    reach: [f64; 2],
}

const DRIVER: Kind = Kind {
    pads: &[[-1.5, 1.5], [-1.5, 0.5], [-1.5, -0.5], [-1.5, -1.5], [1.5, 1.5], [1.5, 0.5], [1.5, -0.5], [1.5, -1.5]],
    size_of_pads: [0.6, 0.5],
    reach: [2.2, 2.2],
};
const TRANSISTOR: Kind =
    Kind { pads: &[[-0.9, -1.0], [0.9, -1.0], [0.0, 1.0]], size_of_pads: [0.8, 0.8], reach: [1.6, 1.7] };
const LIGHT: Kind =
    Kind { pads: &[[-0.8, 0.5], [-0.8, -0.5], [0.8, -0.5], [0.8, 0.5]], size_of_pads: [0.6, 0.4], reach: [1.4, 1.0] };
const SMALL: Kind = Kind { pads: &[[-0.8, 0.0], [0.8, 0.0]], size_of_pads: [0.8, 0.8], reach: [1.4, 0.6] };
const PLUG: Kind = Kind { pads: &[[0.0, 0.0]], size_of_pads: [3.0, 3.0], reach: [1.8, 1.8] };
const LARGE: Kind = Kind {
    pads: &[[-3.0, 3.0], [-3.0, 1.0], [-3.0, -1.0], [-3.0, -3.0], [3.0, 3.0], [3.0, 1.0]],
    size_of_pads: [0.8, 0.8],
    reach: [3.6, 3.6],
};

struct Role {
    value: &'static str,
    kind: Kind,
    /// Of each pad. `#` stands for the number of the channel.
    nets: &'static [&'static str],
    /// In the finished channel, seen from the driver.
    at: [f64; 2],
    angle: i32,
}

const fn role(value: &'static str, kind: Kind, nets: &'static [&'static str], at: [f64; 2], angle: i32) -> Role {
    Role { value, kind, nets, at, angle }
}

const ROLES: [Role; 12] = [
    role("DRV", DRIVER, &["PWM#", "VBAT", "SENSE#", "GND", "BOOT#", "GH#", "PHASE#", "GL#"], [0.0, 0.0], 0),
    role("NMOS", TRANSISTOR, &["GATEH#", "PHASE#", "VBAT"], [8.0, 1.5], 0),
    role("NMOS", TRANSISTOR, &["GATEL#", "SENSE#", "PHASE#"], [8.0, -3.5], 0),
    role("10", SMALL, &["GH#", "GATEH#"], [4.5, 0.5], 0),
    role("10", SMALL, &["GL#", "GATEL#"], [4.5, -1.5], 0),
    role("1m", SMALL, &["SENSE#", "GND"], [12.0, -4.5], 0),
    role("1m", SMALL, &["SENSE#", "GND"], [12.0, -6.1], 0),
    role("100n", SMALL, &["BOOT#", "PHASE#"], [4.5, 3.0], 0),
    role("10u", SMALL, &["VBAT", "GND"], [12.0, 2.5], 0),
    role("10u", SMALL, &["VBAT", "GND"], [12.0, 0.9], 0),
    role("1n", SMALL, &["SENSE#", "GND"], [-4.5, -0.5], 180),
    role("MOTOR", PLUG, &["PHASE#"], [16.5, -2.0], 0),
];

/// Of the finished channel, seen from the driver: net, layer and corners of each way.
const WAYS: [(&str, &str, &[[f64; 2]]); 20] = [
    ("GH1", "F.Cu", &[[1.5, 0.5], [3.7, 0.5]]),
    ("GATEH1", "F.Cu", &[[5.3, 0.5], [7.1, 0.5]]),
    ("GL1", "F.Cu", &[[1.5, -1.5], [3.7, -1.5]]),
    ("GATEL1", "F.Cu", &[[5.3, -1.5], [5.3, -4.5], [7.1, -4.5]]),
    ("BOOT1", "F.Cu", &[[1.5, 1.5], [1.5, 3.0], [3.7, 3.0]]),
    ("PHASE1", "F.Cu", &[[1.5, -0.5], [6.3, -0.5], [8.9, -0.5]]),
    ("PHASE1", "F.Cu", &[[8.9, 0.5], [8.9, -0.5], [8.9, -2.0], [16.5, -2.0]]),
    ("PHASE1", "F.Cu", &[[8.9, -2.0], [8.0, -2.5]]),
    ("PHASE1", "F.Cu", &[[5.3, 3.0], [6.3, 3.0]]),
    ("PHASE1", "B.Cu", &[[6.3, 3.0], [6.3, -0.5]]),
    ("VBAT", "F.Cu", &[[-1.5, 0.5], [-2.7, 0.5]]),
    ("VBAT", "B.Cu", &[[-2.7, 0.5], [-2.7, 4.2], [8.0, 4.2]]),
    ("VBAT", "F.Cu", &[[8.0, 4.2], [8.0, 2.5], [11.2, 2.5], [11.2, 0.9]]),
    ("GND", "F.Cu", &[[12.8, 2.5], [12.8, 0.9], [14.0, 0.9]]),
    ("GND", "F.Cu", &[[12.8, -4.5], [12.8, -6.1], [14.0, -6.1]]),
    ("GND", "F.Cu", &[[-5.3, -0.5], [-6.5, -0.5]]),
    ("GND", "F.Cu", &[[-1.5, -1.5], [-1.5, -2.6]]),
    ("SENSE1", "F.Cu", &[[-1.5, -0.5], [-2.7, -0.5], [-3.7, -0.5]]),
    ("SENSE1", "B.Cu", &[[-2.7, -0.5], [-2.7, -7.5], [10.0, -7.5], [10.0, -4.5]]),
    ("SENSE1", "F.Cu", &[[8.9, -4.5], [10.0, -4.5], [11.2, -4.5], [11.2, -6.1]]),
];
pub const VIAS: [(&str, [f64; 2]); 11] = [
    ("PHASE1", [6.3, 3.0]),
    ("PHASE1", [6.3, -0.5]),
    ("VBAT", [-2.7, 0.5]),
    ("VBAT", [8.0, 4.2]),
    ("GND", [14.0, 0.9]),
    ("GND", [14.0, -6.1]),
    ("GND", [-6.5, -0.5]),
    ("GND", [-1.5, -2.6]),
    ("SENSE1", [-2.7, -0.5]),
    ("SENSE1", [10.0, -4.5]),
    // It joins nothing but two areas.
    ("GND", [16.0, -6.0]),
];
/// Of the ways.
pub const TRACKS: usize = 35;

/// What a test does to the board of `motors` before it looks at it.
pub type Change = fn(&mut Bench);

/// The first channel is finished and joined with the processor and the supply. Of the others only the drivers stand
/// where they are wanted. The rest of the last one lies about at the edge, all others have no place yet.
pub fn motors() -> Bench {
    let mut bench = Bench::new();
    for (channel, components) in CHANNELS.iter().enumerate() {
        for (place, (reference, role)) in components.iter().zip(&ROLES).enumerate() {
            let nets = role.nets.iter().map(|net| net.replace('#', &(channel + 1).to_string())).collect::<Vec<_>>();
            let placed = component(&mut bench, reference, role.kind, &nets);
            placed.value = role.value.into();
            let (at, angle, side) = match (channel, place) {
                (_, 0) => DRIVERS[channel],
                (0, _) => (in_first(role.at), role.angle, Side::Front),
                (3, _) => ([5.0 + 8.0 * place as f64, 4.0], 0, Side::Front),
                _ => continue,
            };
            (placed.at, placed.angle, placed.side) = (mm(at[0], at[1]), Angle::from_degrees(angle), side);
            placed.is_placed = true;
        }
    }
    let processor = component(&mut bench, PROCESSOR, LARGE, &["PWM1", "PWM2", "PWM3", "PWM4", "GND", "VBAT"]);
    (processor.at, processor.is_placed) = (mm(85.0, 50.0), true);
    let input = component(&mut bench, INPUT, SMALL, &["VBAT", "GND"]);
    (input.at, input.is_placed, input.value) = (mm(85.0, 60.0), true, "10u".into());

    for (net, layer, corners) in WAYS {
        way(&mut bench, net, layer, corners.iter().map(|corner| in_first(*corner)));
    }
    for (net, at) in VIAS {
        bench.scene.via_of(net, in_first(at), "F.Cu", "B.Cu");
    }
    let of_motor = rectangle([9.6, -3.3], [16.0, -0.9]).map(in_first);
    area(&mut bench, "PHASE1", &["F.Cu"], &of_motor, 1);
    area(&mut bench, "GND", &["F.Cu", "B.Cu"], &rectangle([1.0, 1.0], [99.0, 99.0]), 0);

    way(&mut bench, "PWM1", "F.Cu", [[13.5, 89.5], [13.5, 96.0], [80.0, 96.0], [80.0, 53.0], [82.0, 53.0]]);
    way(&mut bench, "VBAT", "B.Cu", [[23.0, 92.2], [23.0, 94.5], [90.0, 94.5], [90.0, 62.0], [84.2, 62.0]]);
    way(&mut bench, "VBAT", "B.Cu", [[90.0, 62.0], [90.0, 51.0]]);
    way(&mut bench, "VBAT", "F.Cu", [[84.2, 62.0], [84.2, 60.0]]);
    way(&mut bench, "VBAT", "F.Cu", [[90.0, 51.0], [88.0, 51.0]]);
    for at in [[84.2, 62.0], [90.0, 51.0]] {
        bench.scene.via_of("VBAT", at, "F.Cu", "B.Cu");
    }
    bench
}

/// Without a place, so it lies beside the board.
fn component<'a>(
    bench: &'a mut Bench,
    reference: &str,
    kind: Kind,
    nets: &[impl AsRef<str>],
) -> &'a mut PlacedFootprint {
    let Kind { pads, size_of_pads: [width, height], reach: [across, up] } = kind;
    let pads = pads.iter().zip(1..).map(|([x, y], number)| Pad {
        number: number.to_string(),
        at: mm(*x, *y),
        ..surface_pad(PadShape::Rectangle { size: size(width, height) })
    });
    let courtyard = LayerDrawing {
        layer: Layer::Courtyard(Side::Front),
        shape: Shape::Rectangle { from: mm(-across, -up), to: mm(across, up) },
        width: long(0.05),
        filled: false,
    };
    let own = Footprint { drawings: vec![courtyard], ..footprint(pads.collect()) };
    let beside = mm(105.0, 5.0 * bench.scene.footprints.len() as f64);
    bench.scene.footprint(PlacedFootprint {
        reference: reference.into(),
        is_placed: false,
        nets: nets.iter().map(|net| Some(net.as_ref().into())).collect(),
        ..placed(own, beside, 0, Side::Front)
    });
    change(bench, reference)
}

pub fn resistor(bench: &mut Bench, reference: &str, nets: [&str; 2]) {
    component(bench, reference, SMALL, &nets);
}

/// It hands on what it receives, so several of them make a row.
pub fn light(bench: &mut Bench, reference: &str, [input, output]: [Option<&str>; 2]) {
    let nets = [Some("VBAT"), Some("GND"), input, output].map(|net| net.map(Into::into));
    component(bench, reference, LIGHT, &[""; 4]).nets = nets.into();
}

pub fn change<'a>(bench: &'a mut Bench, reference: &str) -> &'a mut PlacedFootprint {
    let placed = bench.scene.footprints.iter_mut().find(|placed| placed.reference == reference);
    Arc::make_mut(placed.expect("it is on the board"))
}

fn way(bench: &mut Bench, net: &str, layer: &str, corners: impl IntoIterator<Item = [f64; 2]>) {
    let corners: Vec<Point> = corners.into_iter().map(|[x, y]| mm(x, y)).collect();
    for ends in corners.windows(2) {
        bench.scene.track_of(net, layer, ends[0], ends[1]);
    }
}

/// Pads join it on all sides, so that nothing depends on the room for spokes.
pub fn area(bench: &mut Bench, net: &str, layers: &[&str], outline: &[[f64; 2]], first: u32) {
    let area = bench.scene.area_of(net, layers, outline);
    if let AreaKind::Copper { priority, fill, .. } = &mut area.kind {
        (*priority, fill.pads) = (first, AreaJoin::Solid);
    }
}

pub fn in_first([x, y]: [f64; 2]) -> [f64; 2] {
    let ([left, up], ..) = DRIVERS[0];
    [left + x, up + y]
}
