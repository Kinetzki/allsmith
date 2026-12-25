//! Buses, and what is in them.

use super::{Case, case};
use crate::schematics::support::{PROJECT, files, sheet};

pub fn cases() -> Vec<Case> {
    // Four parts with a wire each from the right pin to a bus that runs down at 20 steps.
    let bundle = |file: &str, first: usize, names: [&str; 4]| {
        let bus = sheet(file).bus((20, 4), (20, 40));
        names.into_iter().enumerate().fold(bus, |sheet, (index, name)| {
            let y = 8 + 6 * index as i32;
            let sheet = sheet.part("R", &format!("R{}", first + index), (10, y)).wire((12, y), (18, y)).entry((18, y));
            if name.is_empty() { sheet } else { sheet.label(name, (14, y)) }
        })
    };
    vec![
        case(
            "a bus on one sheet",
            files([bundle(PROJECT, 1, ["D0", "D1", "D0", ""]).label("D[0..3]", (20, 4)).bus((20, 40), (30, 40))]),
            &["R1-2 R3-2"],
        ),
        case(
            "a bus into a sheet",
            files([
                bundle(PROJECT, 1, ["D0", "D1", "D2", "E"]).label("D[0..3]", (20, 4)).bus((20, 40), (40, 40)).within(
                    "S",
                    "sub",
                    (40, 38),
                    &[("D[0..3]", 2)],
                ),
                bundle("sub", 5, ["D0", "D1", "D3", "E"]).upwards("D[0..3]", (20, 4)),
            ]),
            &["R1-2 R5-2", "R2-2 R6-2"],
        ),
        case(
            "a bus of another name into a sheet",
            files([
                bundle(PROJECT, 1, ["A4", "A5", "A6", "A7"]).label("A[4..7]", (20, 4)).bus((20, 40), (40, 40)).within(
                    "S",
                    "sub",
                    (40, 38),
                    &[("D[0..3]", 2)],
                ),
                bundle("sub", 5, ["D3", "D2", "D1", "D0"]).upwards("D[0..3]", (20, 4)),
            ]),
            &["R1-2 R8-2", "R2-2 R7-2", "R3-2 R6-2", "R4-2 R5-2"],
        ),
        case(
            "a bus without a name between two sheets",
            files([
                sheet(PROJECT).bus((40, 10), (60, 10)).within("S1", "one", (40, 8), &[("D[0..3]", 2)]).within(
                    "S2",
                    "two",
                    (60, 8),
                    &[("E[2..5]", 2)],
                ),
                bundle("one", 1, ["D0", "D1", "D2", "D3"]).upwards("D[0..3]", (20, 4)),
                bundle("two", 5, ["E2", "E3", "E4", "E5"]).upwards("E[2..5]", (20, 4)),
            ]),
            &["R1-2 R5-2", "R2-2 R6-2", "R3-2 R7-2", "R4-2 R8-2"],
        ),
        case(
            "groups of nets",
            files([
                bundle(PROJECT, 1, ["I2C.SCL", "I2C.SDA", "SCL", ""])
                    .label("I2C{SDA SCL}", (20, 4))
                    .bus((20, 40), (40, 40))
                    .within("S", "sub", (40, 38), &[("{SCL SDA}", 2)]),
                bundle("sub", 5, ["SCL", "SDA", "", ""]).upwards("{SCL SDA}", (20, 4)),
            ]),
            &["R1-2 R5-2", "R2-2 R6-2"],
        ),
        case(
            "an alias in a group",
            files([
                bundle(PROJECT, 1, ["USB.DP", "USB.DM", "DP", "USB.X1"])
                    .label("USB{PAIR X[0..1]}", (20, 4))
                    .item("(bus_alias \"PAIR\" (members \"DP\" \"DM\"))")
                    .bus((20, 40), (40, 40))
                    .within("S", "sub", (40, 38), &[("{PAIR X[0..1]}", 2)]),
                bundle("sub", 5, ["DP", "DM", "X0", "X1"]).upwards("{PAIR X[0..1]}", (20, 4)),
            ]),
            &["R1-2 R5-2", "R2-2 R6-2", "R4-2 R8-2"],
        ),
        case(
            "an alias that the project keeps",
            {
                let upper =
                    bundle(PROJECT, 1, ["DP", "DM", "USB.DP", ""]).label("{PAIR}", (20, 4)).bus((20, 40), (40, 40));
                let upper = upper.within("S", "sub", (40, 38), &[("{PAIR}", 2)]);
                let mut files = files([upper, bundle("sub", 5, ["DM", "DP", "", ""]).upwards("{PAIR}", (20, 4))]);
                let project = r#"{ "schematic": { "bus_aliases": { " PAIR": ["DP ", "", "DM"] } } }"#;
                files.insert(format!("{PROJECT}.kicad_pro"), project.to_owned());
                files
            },
            &["R1-2 R6-2", "R2-2 R5-2"],
        ),
        case(
            "a global bus",
            files([
                bundle(PROJECT, 1, ["D0", "D1", "", ""]).global("D[0..3]", (20, 4)).within("S", "sub", (40, 38), &[]),
                bundle("sub", 5, ["D0", "D1", "", ""]).global("D[0..3]", (20, 4)),
            ]),
            &["R1-2 R5-2", "R2-2 R6-2"],
        ),
        case(
            "a bus that only the pin of a sheet names",
            files([
                bundle(PROJECT, 1, ["D0", "D1", "E", ""]).bus((20, 40), (40, 40)).within(
                    "S",
                    "sub",
                    (40, 38),
                    &[("D[0..3]", 2)],
                ),
                bundle("sub", 5, ["D0", "D1", "", ""]).upwards("D[0..3]", (20, 4)),
            ]),
            &["R1-2 R5-2", "R2-2 R6-2"],
        ),
        case(
            "parts of a bus into sheets",
            files([
                sheet(PROJECT)
                    .label("IO[0..3]", (20, 4))
                    .bus((20, 4), (20, 40))
                    .bus((30, 10), (40, 10))
                    .label("IO[0..1]", (30, 10))
                    .within("S1", "one", (40, 8), &[("D[0..1]", 2)])
                    .bus((50, 10), (60, 10))
                    .label("IO[2..3]", (50, 10))
                    .within("S2", "two", (60, 8), &[("D[0..1]", 2)])
                    .part("R", "R1", (10, 8))
                    .label("IO0", (12, 8))
                    .part("R", "R2", (10, 14))
                    .label("IO2", (12, 14)),
                bundle("one", 3, ["D0", "D1", "", ""]).upwards("D[0..1]", (20, 4)),
                bundle("two", 7, ["D0", "D1", "", ""]).upwards("D[0..1]", (20, 4)),
            ]),
            &["R1-2 R3-2", "R2-2 R7-2"],
        ),
        case(
            "a bus with two names of different kinds",
            files([bundle(PROJECT, 1, ["D0", "D1", "X", "D0"])
                .label("D[0..1]", (20, 4))
                .label("{D[0..1] X}", (20, 40))
                .part("R", "R5", (40, 8))
                .label("X", (42, 8))]),
            &["R1-2 R4-2", "R3-2 R5-2"],
        ),
        case(
            "a bus with a second name that holds more nets",
            files([
                bundle(PROJECT, 1, ["D0", "D3", "", ""])
                    .label("D[0..1]", (20, 4))
                    .label("D[0..3]", (20, 40))
                    .bus((20, 40), (40, 40))
                    .within("S", "sub", (40, 38), &[("D[0..3]", 2)]),
                bundle("sub", 5, ["D0", "D3", "", ""]).upwards("D[0..3]", (20, 4)),
            ]),
            &["R1-2 R5-2"],
        ),
        case(
            "a net of a bus with a second name",
            files([bundle(PROJECT, 1, ["D0", "D1", "", ""])
                .label("D[0..3]", (20, 4))
                .label("A", (12, 8))
                .label("Z", (12, 14))]),
            &["D0: R1-2", "D1: R2-2"],
        ),
        case(
            "a wire from bus to bus",
            files([bundle(PROJECT, 1, ["D0", "", "", ""])
                .label("D[0..3]", (20, 4))
                .bus((40, 4), (40, 40))
                .label("E[0..3]", (40, 4))
                .part("R", "R5", (50, 8))
                .wire((42, 8), (48, 8))
                .item("(bus_entry (at 53.34 10.16) (size -2.54 2.54) (uuid \"{id}\"))")
                .label("D0", (44, 8))]),
            &["R1-2 R5-1"],
        ),
    ]
}
