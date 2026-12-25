//! A made-up board, as full as boards get that still have to follow the pointer without delay.

use std::f64::consts::TAU;

use allsmith_flat_scene::{Color, FlatScene, Pen, View};

/// Millimetres.
pub const BOARD: [f64; 2] = [160.0, 100.0];

const LAYERS: [(&str, Color); 4] = [
    ("back", [0x4D, 0x7F, 0xC4, 0xFF]),
    ("inner-2", [0xCE, 0x7D, 0x2C, 0xFF]),
    ("inner-1", [0x7F, 0xC8, 0x7F, 0xFF]),
    ("front", [0xC8, 0x34, 0x34, 0xFF]),
];

/// 100,000 strokes and 200,000 triangles in 30 pieces, among them a translucent area over the whole board in each of
/// four layers. The uppermost tracks are `shift` millimetres off their place.
pub fn large_board(shift: f64) -> FlatScene {
    let mut pens = Vec::new();
    for (level, (layer, color)) in (0..).zip(LAYERS) {
        let is_front = layer == "front";
        pens.push(area(&format!("{layer}-area"), color));
        for part in 0..2 {
            let shift = if is_front && part == 1 { shift } else { 0.0 };
            pens.push(tracks(&format!("{layer}-tracks-{part}"), color, level * 10 + part, shift));
        }
        pens.push(pads(&format!("{layer}-pads"), color, level));
        pens.push(vias(&format!("{layer}-vias"), level));
        for part in 0..2 {
            pens.push(texts(&format!("{layer}-texts-{part}"), level * 10 + part));
        }
    }
    pens.extend((0..2).map(|part| air_wires(&format!("air-wires-{part}"), part)));
    FlatScene {
        background: [0x00, 0x10, 0x23, 0xFF],
        view: View { min: [0.0; 2], max: BOARD },
        pieces: pens.into_iter().filter_map(Pen::finish).collect(),
    }
}

/// Spreads any number of places evenly over the board.
fn scattered(seed: u32, index: u32) -> [f64; 2] {
    let step = f64::from(seed * 7919 + index);
    [(step * 0.754_877_666_246_692_7).fract() * BOARD[0], (step * 0.569_840_290_998_053_2).fract() * BOARD[1]]
}

fn beside([x, y]: [f64; 2], angle: f64, distance: f64) -> [f64; 2] {
    let (sin, cos) = angle.sin_cos();
    [x + distance * cos, y + distance * sin]
}

/// 20,000 triangles.
fn area(name: &str, [red, green, blue, _]: Color) -> Pen {
    const CELLS: u32 = 100;
    let mut pen = Pen::new(name, [red, green, blue, 0x60]);
    let step = |axis: usize, index: u32| BOARD[axis] * f64::from(index) / f64::from(CELLS);
    let corners: Vec<[f64; 2]> = (0..=CELLS).flat_map(|y| (0..=CELLS).map(move |x| [step(0, x), step(1, y)])).collect();
    let triangles = (0..CELLS * CELLS).flat_map(|cell| {
        let corner = cell + cell / CELLS;
        let above = corner + CELLS + 1;
        [[corner, corner + 1, above + 1], [corner, above + 1, above]]
    });
    pen.item(name).surface(&corners, triangles);
    pen
}

/// 1,250 tracks of 4 strokes.
fn tracks(name: &str, color: Color, seed: u32, shift: f64) -> Pen {
    let mut pen = Pen::new(name, color);
    for index in 0..1250 {
        let [x, y] = scattered(seed, index);
        let mut at = [x + shift, y];
        pen.item(format!("{name}/{index}"));
        for turn in 0..4 {
            let next = beside(at, f64::from(index + turn % 2) * TAU / 8.0, 2.0);
            pen.stroke(at, next, 0.2);
            at = next;
        }
    }
    pen
}

/// 5,000 pads of 6 triangles.
fn pads(name: &str, color: Color, seed: u32) -> Pen {
    let mut pen = Pen::new(name, color);
    for index in 0..5000 {
        let middle = scattered(seed + 100, index);
        let corners: Vec<[f64; 2]> =
            (0..8).map(|corner| beside(middle, (f64::from(corner) + 0.5) * TAU / 8.0, 0.4)).collect();
        pen.item(format!("{name}/{index}")).surface(&corners, (1..7).map(|corner| [0, corner, corner + 1]));
    }
    pen
}

/// 3,750 dots.
fn vias(name: &str, seed: u32) -> Pen {
    let mut pen = Pen::new(name, [0xEC, 0xEC, 0xEC, 0xFF]);
    for index in 0..3750 {
        let at = scattered(seed + 200, index);
        pen.item(format!("{name}/{index}")).stroke(at, at, 0.5);
    }
    pen
}

/// 500 words of 10 strokes.
fn texts(name: &str, seed: u32) -> Pen {
    let mut pen = Pen::new(name, [0xF2, 0xED, 0xA1, 0xFF]);
    for index in 0..500 {
        let mut at = scattered(seed + 300, index);
        pen.item(format!("{name}/{index}"));
        for stroke in 0..10 {
            let next = beside(at, if stroke % 2 == 0 { 1.2 } else { -1.2 }, 0.8);
            pen.stroke(at, next, 0.12);
            at = next;
        }
    }
    pen
}

/// 2,500 lines as thin as the screen allows.
fn air_wires(name: &str, seed: u32) -> Pen {
    let mut pen = Pen::new(name, [0xFF, 0xFF, 0xFF, 0x80]);
    for index in 0..2500 {
        let from = scattered(seed + 400, index);
        pen.item(format!("{name}/{index}")).stroke(from, beside(from, f64::from(index), 20.0), 0.0);
    }
    pen
}
