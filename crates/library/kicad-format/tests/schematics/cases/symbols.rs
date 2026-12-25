//! What symbols say about their pins.

use super::{Case, case};
use crate::schematics::support::{PROJECT, Sheet, Spot, files, sheet};

/// How a symbol is turned and mirrored in the file, and where pin 1, to its left, and pin 2, above it, come to stand.
/// `x` mirrors top to bottom and `y` left to right, both after turning.
pub const TURNS: [(&str, Spot, Spot); 8] = [
    ("0", (-2, 0), (0, -2)),
    ("90", (0, 2), (-2, 0)),
    ("180", (2, 0), (0, 2)),
    ("270", (0, -2), (2, 0)),
    ("0) (mirror x", (-2, 0), (0, 2)),
    ("0) (mirror y", (2, 0), (0, -2)),
    ("90) (mirror x", (0, -2), (-2, 0)),
    ("90) (mirror y", (0, 2), (2, 0)),
];

fn turned() -> Sheet {
    let mut all = sheet(PROJECT);
    for (index, (turn, first, second)) in TURNS.into_iter().enumerate() {
        let at = (10 + 10 * index as i32, 20);
        all = all.turned("Angle", &format!("A{}", index + 1), at, turn);
        all = all.label("Left", (at.0 + first.0, at.1 + first.1)).label("Up", (at.0 + second.0, at.1 + second.1));
    }
    all
}

pub fn cases() -> Vec<Case> {
    vec![
        case(
            "a pin that must stay unconnected",
            files([sheet(PROJECT).part("Open", "U1", (10, 20)).part("R", "R1", (22, 20)).wire((12, 20), (20, 20))]),
            &[],
        ),
        case(
            "pins that are joined in the symbol",
            files([sheet(PROJECT)
                .part("Link", "J1", (10, 20))
                .part("Twin", "J2", (22, 20))
                .wire((12, 20), (20, 20))
                .part("R", "R1", (36, 20))
                .wire((24, 20), (34, 20))
                .part("R", "R2", (6, 20))
                .part("Link", "J3", (22, 40))]),
            &["J1-1 J1-2 J2-1 R1-1 R2-2", "J3-1 J3-2"],
        ),
        case(
            "pins with several numbers",
            files([sheet(PROJECT)
                .part("Stack", "J1", (10, 20))
                .part("R", "R1", (6, 20))
                .part("R", "R2", (14, 20))
                .part("Stack", "J2", (30, 20))]),
            &["J1-1 J1-2 J1-3 J1-4 R1-2 R2-1", "J1-5 J1-A1 J1-A12", "J2-1 J2-2 J2-3 J2-4", "J2-5 J2-A1 J2-A12"],
        ),
        case(
            "symbols that are turned and mirrored",
            files([turned()]),
            &["Left: A1-1 A2-1 A3-1 A4-1 A5-1 A6-1 A7-1 A8-1", "Up: A1-2 A2-2 A3-2 A4-2 A5-2 A6-2 A7-2 A8-2"],
        ),
        case(
            "units on two sheets",
            files([
                sheet(PROJECT).part("Dual", "U1A", (10, 20)).global("A", (8, 20)).within("S", "sub", (40, 10), &[]),
                sheet("sub").part("Dual", "U1B", (10, 20)).global("A", (12, 20)).part("R", "R1", (6, 20)),
            ]),
            &["R1-2 U1-3", "U1-1 U1-4"],
        ),
    ]
}
