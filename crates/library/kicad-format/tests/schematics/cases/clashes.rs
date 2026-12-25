//! Different names that hold everywhere, at one net.

use super::{Case, case};
use crate::schematics::support::{PROJECT, Sheet, files, sheet};

/// A part whose pin 2 leads to the pin `IN` of a sheet called `S`.
fn above(reference: &str) -> Sheet {
    let sheet = sheet(PROJECT).part("R", reference, (10, 10));
    sheet.wire((12, 10), (40, 10)).within("S", "sub", (40, 8), &[("IN", 2)])
}

pub fn cases() -> Vec<Case> {
    let at = (8, 10);
    let inner = |file: &str, reference: &str| sheet(file).part("R", reference, (10, 10)).upwards("IN", at);
    vec![
        case(
            "global names that belong together because others do",
            files([
                above("R1").global("B", (12, 10)).global("C", (12, 10)).part("R", "R3", (10, 40)).global("D", (8, 40)),
                sheet("sub").part("R", "R2", (10, 10)).global("C", at).global("D", at),
            ]),
            &["B: R1-2 R2-1 R3-1"],
        ),
        case(
            "one file as two sheets with different supplies",
            files([
                sheet(PROJECT)
                    .part("R", "R1", (10, 10))
                    .supply("VCC", "+12V", (12, 10))
                    .wire((12, 10), (40, 10))
                    .within("S1", "sub", (40, 8), &[("IN", 2)])
                    .part("R", "R2", (10, 40))
                    .supply("VCC", "+5V", (12, 40))
                    .wire((12, 40), (40, 40))
                    .within("S2", "sub", (40, 38), &[("IN", 2)])
                    .part("R", "R5", (10, 50))
                    .supply("VCC", "VCC", (8, 50)),
                sheet("sub")
                    .part_of("R", &[("S1", "R3"), ("S2", "R4")], (10, 10))
                    .supply("VCC", "VCC", at)
                    .upwards("IN", at),
            ]),
            &["+12V: R1-2 R3-1", "+5V: R2-2 R4-1", "VCC: R5-1"],
        ),
        case(
            "a supply above a sheet and another one in it",
            files([
                above("R1").supply("VCC", "VCC", (12, 10)).part("R", "R3", (10, 40)).supply("VCC", "+5V", (8, 40)),
                inner("sub", "R2").supply("VCC", "+5V", at).part("R", "R4", (10, 40)).supply("VCC", "+5V", (8, 40)),
            ]),
            &["+5V: R3-1", "VCC: R1-2 R2-1 R4-1"],
        ),
        case(
            "a supply above a sheet and a global label in it",
            files([above("R1").supply("GND", "GND", (12, 10)), inner("sub", "R2").global("A", at)]),
            &["GND: R1-2 R2-1"],
        ),
        case(
            "a global name two sheets above another one",
            files([
                above("R1").global("Z", (12, 10)).part("R", "R4", (10, 40)).global("A", (8, 40)),
                sheet("sub").upwards("IN", (30, 10)).wire((30, 10), (40, 10)).within(
                    "T",
                    "deep",
                    (40, 8),
                    &[("IN", 2)],
                ),
                inner("deep", "R2").global("A", at).part("R", "R3", (10, 40)).global("A", (8, 40)),
            ]),
            &["A: R4-1", "Z: R1-2 R2-1 R3-1"],
        ),
        case(
            "a net that leads on both upwards and downwards comes last",
            files([above("R1").global("A", (12, 10)).upwards("OUT", (12, 10)), inner("sub", "R2").global("Z", at)]),
            &["Z: R1-2 R2-1"],
        ),
        case(
            "a file that is used on an earlier page, too",
            files([
                sheet(PROJECT).within("S", "inner", (40, 8), &[("IN", 2)]).numbered(
                    "T",
                    "outer",
                    (60, 8),
                    &[],
                    ("", "3"),
                ),
                sheet("outer").part("R", "R1", (10, 10)).global("A", (12, 10)).wire((12, 10), (40, 10)).numbered(
                    "U",
                    "inner",
                    (40, 8),
                    &[("IN", 2)],
                    ("T", "4"),
                ),
                sheet("inner").part_of("R", &[("S", "R2"), ("T/U", "R3")], (10, 10)).upwards("IN", at).global("Z", at),
            ]),
            &["Z: R1-2 R2-1 R3-1"],
        ),
        case(
            "a net of a global bus with a supply of its own on one sheet",
            files([
                sheet(PROJECT)
                    .part("R", "R1", (10, 10))
                    .label("D0", at)
                    .supply("VCC", "+5V", at)
                    .bus((30, 10), (30, 30))
                    .global("{D0 D1}", (30, 10))
                    .within("S", "sub", (40, 8), &[]),
                sheet("sub")
                    .part("R", "R2", (10, 10))
                    .label("D0", at)
                    .bus((30, 10), (30, 30))
                    .global("{D0 D1}", (30, 10)),
            ]),
            &["+5V: R1-1", "D0: R2-1"],
        ),
    ]
}
