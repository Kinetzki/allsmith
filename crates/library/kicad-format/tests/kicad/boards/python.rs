//! KiCad's own Python.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use allsmith_kicad_format::testing::kicad;
use serde::de::DeserializeOwned;

/// What a script finds out about boards, and what KiCad remarks meanwhile. The script gets the path for its result and
/// those of the boards. It has to send KiCad's remarks to stderr, because they come in windows otherwise.
pub fn ask<T: DeserializeOwned>(script: &str, boards: &[PathBuf]) -> (T, String) {
    let folder = tempfile::tempdir().unwrap();
    let place = |name: &str| -> PathBuf { Path::join(folder.path(), name) };
    fs::write(place("script.py"), script).unwrap();
    let python = kicad().join("bin/python.exe");
    let output = place("result.json");
    let run = Command::new(python).arg("-I").arg(place("script.py")).arg(&output).args(boards).output().unwrap();
    let remarks: String = String::from_utf8_lossy(&run.stderr)
        .split_inclusive('\n')
        // KiCad and its Python bring the same library for pictures, which says so at every start.
        .filter(|line| !line.starts_with("Adding duplicate image handler for "))
        .collect();
    assert!(run.status.success(), "KiCad cannot do it: {remarks}");
    (serde_json::from_slice(&fs::read(output).unwrap()).unwrap(), remarks)
}
