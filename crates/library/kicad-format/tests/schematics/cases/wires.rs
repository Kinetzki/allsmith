//! What touches on one sheet.

use super::{Case, case};
use crate::schematics::support::{PROJECT, Sheet, files, sheet};

/// `R1` and `R2` side by side with a wire from pin 2 to pin 1. `R3` is above, `R4` below the middle of the wire, both
/// upright.
fn four() -> Sheet {
    sheet(PROJECT)
        .part("R", "R1", (10, 20))
        .part("R", "R2", (22, 20))
        .wire((12, 20), (20, 20))
        .turned("R", "R3", (16, 10), "90")
        .turned("R", "R4", (16, 30), "90")
}

pub fn cases() -> Vec<Case> {
    vec![
        case("a wire", files([four()]), &["R1-2 R2-1"]),
        case("a wire that ends on another", files([four().wire((16, 12), (16, 20))]), &["R1-2 R2-1"]),
        case(
            "a wire that ends on another at a dot",
            files([four().wire((16, 12), (16, 20)).dot((16, 20))]),
            &["R1-2 R2-1 R3-1"],
        ),
        case("wires that cross", files([four().wire((16, 12), (16, 28))]), &["R1-2 R2-1", "R3-1 R4-2"]),
        case(
            "wires that cross at a dot",
            files([four().wire((16, 12), (16, 28)).dot((16, 20))]),
            &["R1-2 R2-1 R3-1 R4-2"],
        ),
        case(
            "wires that cross under a label",
            files([four().wire((16, 12), (16, 28)).label("A", (16, 20))]),
            &["R1-2 R2-1 R3-1 R4-2"],
        ),
        case(
            "wires that cross at the mark of a net class",
            files([four()
                .wire((16, 12), (16, 28))
                .item("(netclass_flag \"\" (length 2.54) (shape round) (at 20.32 25.4 0) (uuid \"{id}\"))")]),
            &["R1-2 R2-1 R3-1 R4-2"],
        ),
        case(
            "a wire in two pieces across another",
            files([four().wire((16, 12), (16, 20)).wire((16, 20), (16, 28))]),
            &["R1-2 R2-1", "R3-1 R4-2"],
        ),
        case(
            "wires in two pieces each that meet",
            files([sheet(PROJECT)
                .part("R", "R1", (10, 20))
                .part("R", "R2", (22, 20))
                .wire((12, 20), (16, 20))
                .wire((16, 20), (20, 20))
                .turned("R", "R3", (16, 10), "90")
                .turned("R", "R4", (16, 30), "90")
                .wire((16, 12), (16, 20))
                .wire((16, 20), (16, 28))]),
            &["R1-2 R2-1 R3-1 R4-2"],
        ),
        case("a pin on a wire", files([four().part("R", "R5", (18, 20))]), &["R1-2 R2-1 R5-2"]),
        case("a pin in the middle of a wire", files([four().part("R", "R5", (16, 20))]), &["R1-2 R2-1"]),
        case(
            "a pin at a dot on a wire",
            files([four().turned("R", "R5", (16, 22), "90").dot((16, 20))]),
            &["R1-2 R2-1 R5-2"],
        ),
        case(
            "a label at a pin on a wire",
            files([four().turned("R", "R5", (16, 22), "90").label("A", (16, 20))]),
            &["R1-2 R2-1"],
        ),
        case(
            "pins at the same place",
            files([sheet(PROJECT).part("R", "R1", (10, 20)).part("R", "R2", (14, 20))]),
            &["R1-2 R2-1"],
        ),
        case(
            "a wire without a length",
            files([four().wire((16, 20), (16, 20)).wire((16, 12), (16, 20))]),
            &["R1-2 R2-1"],
        ),
        case(
            "a slanted wire with a label beside it",
            files([sheet(PROJECT)
                .part("R", "R1", (10, 20))
                .part("R", "R2", (22, 23))
                .wire((12, 20), (20, 23))
                .part("R", "R3", (40, 40))
                .label("A", (38, 40))
                .item("(label \"A\" (at 20.32 27.305 0) (uuid \"{id}\"))")]),
            &["R1-2 R2-1 R3-1"],
        ),
        case(
            "a mark for an unused pin on a wire",
            files([four().unused((20, 20)).wire((16, 12), (16, 16)).unused((16, 16))]),
            &["R1-2 R2-1"],
        ),
    ]
}
