//! Pins of sheets, and the labels they lead to.

use super::{Case, case};
use crate::schematics::support::{PROJECT, files, sheet};

pub fn cases() -> Vec<Case> {
    let pair = |file: &str| sheet(file).part("R", "R1", (10, 10)).part("R", "R2", (10, 16));
    vec![
        case(
            "a pin of a sheet",
            files([
                pair(PROJECT).wire((12, 10), (40, 10)).within("S", "sub", (40, 8), &[("IN", 2)]),
                sheet("sub")
                    .part("R", "R3", (10, 10))
                    .upwards("IN", (8, 10))
                    .part("R", "R4", (10, 16))
                    .label("IN", (8, 16)),
            ]),
            &["R1-2 R3-1 R4-1"],
        ),
        case(
            "a pin of a sheet in the middle of a wire",
            files([
                pair(PROJECT).wire((40, 4), (40, 20)).wire((40, 4), (12, 10)).within("S", "sub", (40, 8), &[("IN", 2)]),
                sheet("sub").part("R", "R3", (10, 10)).upwards("IN", (8, 10)),
            ]),
            &["R1-2 R3-1"],
        ),
        case(
            "two sheets with pins of the same name",
            files([
                pair(PROJECT).within("S1", "one", (40, 8), &[("OUT", 2)]).within("S2", "two", (60, 8), &[("OUT", 2)]),
                sheet("one").part("R", "R3", (10, 10)).upwards("OUT", (8, 10)),
                sheet("two").part("R", "R4", (10, 10)).upwards("OUT", (8, 10)),
            ]),
            &[],
        ),
        case(
            "a pin of a sheet and a label of the same name",
            files([
                pair(PROJECT).label("OUT", (12, 10)).within("S1", "one", (40, 8), &[("OUT", 2)]),
                sheet("one").part("R", "R3", (10, 10)).upwards("OUT", (8, 10)),
            ]),
            &[],
        ),
        case(
            "a pin of a sheet and a second name of another net",
            files([
                pair(PROJECT).label("A", (12, 10)).label("OUT", (12, 10)).wire((36, 10), (40, 10)).within(
                    "S1",
                    "one",
                    (40, 8),
                    &[("OUT", 2)],
                ),
                sheet("one").part("R", "R3", (10, 10)).upwards("OUT", (8, 10)),
            ]),
            &["R1-2 R3-1"],
        ),
        case(
            "two pins of one name at a sheet, and a second name of another net",
            files([
                pair(PROJECT).label("A", (12, 10)).label("OUT", (12, 10)).wire((12, 16), (40, 14)).within(
                    "S1",
                    "one",
                    (40, 8),
                    &[("OUT", 2), ("OUT", 6)],
                ),
                sheet("one").part("R", "R3", (10, 10)).upwards("OUT", (8, 10)),
            ]),
            &["R1-2 R2-2 R3-1"],
        ),
        case(
            "a pin of a sheet and a second name of another net, and a global one",
            files([
                pair(PROJECT).label("A", (12, 10)).label("OUT", (12, 10)).global("OUT", (12, 16)).within(
                    "S1",
                    "one",
                    (40, 8),
                    &[("OUT", 2)],
                ),
                sheet("one").part("R", "R3", (10, 10)).upwards("OUT", (8, 10)),
            ]),
            &["R1-2 R2-2"],
        ),
        case(
            "through a sheet and the one within it",
            files([
                pair(PROJECT).wire((12, 10), (40, 10)).within("S", "sub", (40, 8), &[("IN", 2)]),
                sheet("sub").upwards("IN", (30, 10)).wire((30, 10), (40, 10)).within("T", "deep", (40, 8), &[("X", 2)]),
                sheet("deep").part("R", "R3", (10, 10)).upwards("X", (8, 10)),
            ]),
            &["R1-2 R3-1"],
        ),
        case(
            "one file as two sheets",
            files([
                pair(PROJECT).wire((12, 10), (40, 10)).within("S1", "sub", (40, 8), &[("IN", 2)]).within(
                    "S2",
                    "sub",
                    (60, 8),
                    &[("IN", 2)],
                ),
                sheet("sub")
                    .part_of("R", &[("S1", "R3"), ("S2", "R4")], (10, 10))
                    .upwards("IN", (8, 10))
                    .label("A", (12, 10))
                    .part_of("R", &[("S1", "R5"), ("S2", "R6")], (10, 16))
                    .label("A", (12, 16))
                    .part_of("R", &[("S1", "R7"), ("S2", "R8")], (10, 22))
                    .global("G", (12, 22)),
            ]),
            &["R1-2 R3-1", "R3-2 R5-2", "R4-2 R6-2", "R7-2 R8-2"],
        ),
        case(
            "two sheets of the same name",
            files([
                pair(PROJECT).within("S", "one", (40, 8), &[]).within("S", "two", (60, 8), &[]),
                sheet("one").part("R", "R3", (10, 10)).label("A", (8, 10)),
                sheet("two").part("R", "R4", (10, 10)).label("A", (8, 10)),
            ]),
            &["R3-1 R4-1"],
        ),
    ]
}
