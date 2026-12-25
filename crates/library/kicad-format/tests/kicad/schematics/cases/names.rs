//! What nets are called, and which names join them.

use super::{Case, case};
use crate::schematics::support::{PROJECT, Sheet, files, sheet};

/// Four parts without wires. Pin 1 of each can be given a name at the steps 10, 16, 22 and 28 from the top.
fn apart(file: &str, first: usize) -> Sheet {
    let place = |index: usize| (10, 10 + 6 * index as i32);
    (0..4).fold(sheet(file), |sheet, index| sheet.part("R", &format!("R{}", first + index), place(index)))
}

pub fn cases() -> Vec<Case> {
    [that_join(), of_one_net(), of_two_sheets()].into_iter().flatten().collect()
}

fn that_join() -> Vec<Case> {
    vec![
        case(
            "the same name twice on a sheet",
            files([apart(PROJECT, 1).label("A", (8, 10)).label("A", (8, 16)).label("B", (8, 22))]),
            &["R1-1 R2-1"],
        ),
        case(
            "names of different kinds on a sheet",
            files([apart(PROJECT, 1)
                .label("A", (8, 10))
                .global("A", (8, 16))
                .upwards("A", (8, 22))
                .label("a", (8, 28))]),
            &["R1-1 R2-1 R3-1"],
        ),
        case(
            "two names on a net",
            files([apart(PROJECT, 1).label("A", (8, 10)).label("B", (8, 10)).label("A", (8, 16)).label("B", (8, 22))]),
            &["R1-1 R2-1 R3-1"],
        ),
        case(
            "the same names on two sheets",
            files([
                apart(PROJECT, 1).label("A", (8, 10)).global("B", (8, 16)).within("S", "sub", (40, 10), &[]),
                apart("sub", 5).label("A", (8, 10)).global("B", (8, 16)).label("B", (8, 22)),
            ]),
            &["R2-1 R6-1 R7-1"],
        ),
        case(
            "a name with escapes",
            files([apart(PROJECT, 1).label("A{slash}B", (8, 10)).label("A/B", (8, 16)).label("~{A}", (8, 22))]),
            &["R1-1 R2-1"],
        ),
        case(
            "names of sheets as parts of names",
            files([
                apart(PROJECT, 1).global("S1_X", (8, 10)).within("S1", "sub", (40, 10), &[]),
                apart("sub", 5).global("${SHEETNAME}_X", (8, 10)),
            ]),
            &["R1-1 R5-1"],
        ),
    ]
}

/// Several names at the same net, of which KiCad takes one.
fn of_one_net() -> Vec<Case> {
    let one = || sheet(PROJECT).part("R", "R1", (10, 10));
    let at = (8, 10);
    let within = |sheet: Sheet, inner: Sheet| {
        files([sheet.wire((12, 10), (40, 10)).within("S", "sub", (40, 8), &[("IN", 2)]), inner])
    };
    let inner = || sheet("sub").part("R", "R2", (10, 10)).upwards("IN", at);
    vec![
        case(
            "a global name comes before a supply",
            files([one().supply("GND", "GND", at).label("A", at).global("Z", at)]),
            &["Z: R1-1"],
        ),
        case(
            "a supply comes before a supply of its sheet",
            files([one().supply("Local", "A", at).supply("GND", "GND", at)]),
            &["GND: R1-1"],
        ),
        case(
            "a supply of its sheet comes before a local name",
            files([one().label("A", at).supply("Local", "Z", at)]),
            &["Z: R1-1"],
        ),
        case(
            "a local name comes before one that leads upwards",
            files([one().upwards("A", at).label("Z", at)]),
            &["Z: R1-1"],
        ),
        case(
            "the alphabet decides between names of a kind",
            files([one().label("B", at).label("A", at)]),
            &["A: R1-1"],
        ),
        case("large letters come before small ones", files([one().label("b", at).label("C", at)]), &["C: R1-1"]),
        case(
            "the alphabet also decides between global names",
            files([one().global("B", at).global("A", at)]),
            &["A: R1-1"],
        ),
        case("a name like that of a pad comes last", files([one().label("A-Pad1", at).label("Z", at)]), &["Z: R1-1"]),
        case(
            "a name above a sheet comes before one of the same kind within",
            within(one().label("Z", (12, 10)), inner().label("A", at)),
            &["Z: R1-2 R2-1"],
        ),
        case(
            "a local name within a sheet comes before the pin of the sheet",
            within(one(), inner().label("Z", at)),
            &["Z: R1-2 R2-1"],
        ),
        case(
            "a global name within a sheet comes before a local one above",
            within(one().label("A", (12, 10)), inner().global("Z", at)),
            &["Z: R1-2 R2-1"],
        ),
        case(
            "an output of a sheet comes before other pins of sheets",
            files([
                one().wire((12, 10), (60, 10)).dot((40, 10)).within("S1", "one", (40, 8), &[("A", 2)]).within(
                    "S2",
                    "two",
                    (60, 8),
                    &[("Z>", 2)],
                ),
                sheet("one"),
                sheet("two"),
            ]),
            &["Z: R1-2"],
        ),
        case(
            "the first sheet by the alphabet decides between names that lead upwards",
            files([
                sheet(PROJECT).wire((40, 10), (60, 10)).within("S2", "two", (40, 8), &[("A", 2)]).within(
                    "S1",
                    "one",
                    (60, 8),
                    &[("Z", 2)],
                ),
                sheet("one").part("R", "R1", (10, 10)).upwards("Z", at),
                sheet("two").part("R", "R2", (10, 10)).upwards("A", at),
            ]),
            &["Z: R1-1 R2-1"],
        ),
    ]
}

/// The same name for different nets.
fn of_two_sheets() -> Vec<Case> {
    let with =
        |file: &str, reference: &str, name: &str| sheet(file).part("R", reference, (10, 10)).label(name, (8, 10));
    let two = || sheet(PROJECT).within("Left", "one", (40, 10), &[]).within("Right", "two", (60, 10), &[]);
    vec![
        case(
            "a local name on two sheets",
            files([two(), with("one", "R1", "SDA"), with("two", "R2", "SDA")]),
            &["Left/SDA: R1-1", "Right/SDA: R2-1"],
        ),
        case(
            "a local name on the first sheet and on two others",
            files([
                two().part("R", "R3", (10, 10)).label("SDA", (8, 10)),
                with("one", "R1", "SDA"),
                with("two", "R2", "SDA"),
            ]),
            &["Left/SDA: R1-1", "Right/SDA: R2-1", "SDA: R3-1"],
        ),
        case(
            "a local name that is global on another sheet",
            files([two(), with("one", "R1", "SDA"), sheet("two").part("R", "R2", (10, 10)).global("SDA", (8, 10))]),
            &["Left/SDA: R1-1", "SDA: R2-1"],
        ),
        case(
            "a local name on sheets within sheets",
            files([
                two(),
                with("one", "R1", "SDA").within("Deep", "three", (40, 10), &[]),
                with("two", "R2", "SCL"),
                with("three", "R3", "SDA"),
            ]),
            &["Left/SDA: R1-1", "SCL: R2-1", "Left/Deep/SDA: R3-1"],
        ),
    ]
}
