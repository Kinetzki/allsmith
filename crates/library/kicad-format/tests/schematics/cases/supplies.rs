//! Supply symbols, and pins that belong to a supply without being drawn.

use super::{Case, case};
use crate::schematics::support::{PROJECT, files, sheet};

pub fn cases() -> Vec<Case> {
    let two = |file: &str, first: usize| {
        let sheet = sheet(file).part("R", &format!("R{first}"), (10, 10));
        sheet.part("R", &format!("R{}", first + 1), (10, 16))
    };
    vec![
        case(
            "supply symbols on two sheets",
            files([
                two(PROJECT, 1).supply("GND", "GND", (8, 10)).supply("VCC", "+5V", (8, 16)).within(
                    "S",
                    "sub",
                    (40, 10),
                    &[],
                ),
                two("sub", 3).supply("VCC", "GND", (8, 10)).supply("GND", "GND", (12, 10)).label("+5V", (8, 16)),
            ]),
            &["R1-1 R3-1 R3-2"],
        ),
        case(
            "a global label and a supply symbol",
            files([
                two(PROJECT, 1).supply("GND", "GND", (8, 10)).within("S", "sub", (40, 10), &[]),
                two("sub", 3).global("GND", (8, 10)),
            ]),
            &["R1-1 R3-1"],
        ),
        case(
            "local supply symbols",
            files([
                two(PROJECT, 1).supply("Local", "GND", (8, 10)).label("GND", (8, 16)).within("S", "sub", (40, 10), &[]),
                two("sub", 3).supply("Local", "GND", (8, 10)).supply("Local", "GND", (8, 16)),
            ]),
            &["R1-1 R2-1", "R3-1 R4-1"],
        ),
        case(
            "hidden supply pins",
            files([
                two(PROJECT, 1)
                    .part("Chip", "U1", (30, 20))
                    .part("Chip", "U2", (30, 40))
                    .supply("VCC", "VCC", (8, 10))
                    .label("GND", (8, 16))
                    .within("S", "sub", (40, 10), &[]),
                two("sub", 3).part("Chip", "U3", (30, 20)).label("VCC", (8, 10)).global("GND", (8, 16)),
            ]),
            &["R1-1 R3-1 U1-2 U2-2 U3-2", "R2-1 R4-1 U1-3 U2-3 U3-3"],
        ),
        case(
            "a hidden supply pin on another net",
            files([two(PROJECT, 1)
                .part("Chip", "U1", (30, 20))
                .part("Chip", "U2", (30, 40))
                .global("+5V", (30, 18))
                .global("+5V", (8, 10))
                .label("VCC", (8, 16))]),
            &["R1-1 R2-1 U1-2 U2-2", "U1-3 U2-3"],
        ),
        case(
            "marks do not name a net",
            files([two(PROJECT, 1).supply("Flag", "PWR_FLAG", (8, 10)).supply("Flag", "PWR_FLAG", (8, 16))]),
            &[],
        ),
    ]
}
