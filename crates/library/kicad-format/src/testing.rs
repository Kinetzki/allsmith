//! For the tests of everything that has to do with projects of KiCad.

use std::{env, path::PathBuf};

use crate::ModelPlace;

/// A small project: its files by their paths, seen from its folder.
///
/// `R1` and `D1` stand on the first sheet, `C1` on the second one. According to KiCad, schematic and board differ in
/// four places: the value of `R1` is 330 or 10k, pad 1 of `D1` is connected to `GND` or to nothing, `C1` is missing on
/// the board, and the hole `H1` is missing in the schematic. allsmith leaves out the rule in the `.kicad_dru`.
pub const BLINKER: [(&str, &str); 5] = [
    ("blinker.kicad_pro", include_str!("testing/blinker/blinker.kicad_pro")),
    ("blinker.kicad_dru", include_str!("testing/blinker/blinker.kicad_dru")),
    ("blinker.kicad_sch", include_str!("testing/blinker/blinker.kicad_sch")),
    ("blinker.kicad_pcb", include_str!("testing/blinker/blinker.kicad_pcb")),
    ("sheets/supply.kicad_sch", include_str!("testing/blinker/sheets/supply.kicad_sch")),
];

/// For a project that needs no files with models.
pub fn no_models(_: ModelPlace<'_>) -> Result<Vec<u8>, String> {
    Err("the test has no models".to_owned())
}

/// The folder of KiCad 10, for the tests that compare with it.
///
/// # Panics
///
/// When it is not installed. Such a test would otherwise pass without having compared anything.
pub fn kicad() -> PathBuf {
    let places = [("LOCALAPPDATA", "Programs/KiCad/10.0"), ("ProgramFiles", "KiCad/10.0")];
    let folders = places.into_iter().filter_map(|(base, path)| Some(PathBuf::from(env::var_os(base)?).join(path)));
    let mut installed = folders.filter(|folder| folder.join("bin/kicad-cli.exe").is_file());
    installed.next().expect("this test compares with KiCad 10, which is not installed")
}
