//! Small schematics, each about one of the rules by which KiCad connects and names.

mod buses;
mod clashes;
mod names;
mod sheets;
mod supplies;
pub mod symbols;
mod wires;

use super::support::{Files, PROJECT, files, sheet};

pub struct Case {
    pub about: &'static str,
    pub files: Files,
    /// All nets with more than one pin, such as `R1-2 R2-1`. Where it matters what one is called, that stands in
    /// front, as in `VCC: R1-1`.
    pub nets: &'static [&'static str],
}

fn case(about: &'static str, files: Files, nets: &'static [&'static str]) -> Case {
    Case { about, files, nets }
}

pub fn all() -> Vec<Case> {
    let topics = [
        wires::cases(),
        names::cases(),
        clashes::cases(),
        supplies::cases(),
        symbols::cases(),
        sheets::cases(),
        buses::cases(),
    ];
    topics.into_iter().flatten().collect()
}

/// Wires that lie on each other. KiCad's editor makes one wire of them when it opens the file, and so do we.
/// `kicad-cli` does not, and leaves them apart.
pub fn wires_on_each_other() -> Case {
    let parts = sheet(PROJECT).part("R", "R1", (10, 20)).part("R", "R2", (22, 20));
    let files = files([parts.wire((12, 20), (18, 20)).wire((14, 20), (20, 20))]);
    case("a wire that lies on another", files, &["R1-2 R2-1"])
}
