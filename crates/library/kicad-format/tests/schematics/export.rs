//! Asks KiCad itself, which has to be installed for these tests.

use std::{fs, path::Path, process::Command};

use allsmith_kicad_format::testing::kicad;

use super::netlist::{self, KicadNetlist};

/// KiCad writes beside the files that it reads, so these have to be copies.
pub fn netlist(schematic: &Path) -> KicadNetlist {
    let written = schematic.with_extension("net");
    let output = Command::new(kicad().join("bin/kicad-cli.exe"))
        .args(["sch", "export", "netlist", "--format", "kicadsexpr", "--output"])
        .args([&written, schematic])
        .output()
        .unwrap();
    assert!(output.status.success(), "KiCad writes no netlist: {}", String::from_utf8_lossy(&output.stderr));
    netlist::read(&fs::read_to_string(&written).unwrap())
}
