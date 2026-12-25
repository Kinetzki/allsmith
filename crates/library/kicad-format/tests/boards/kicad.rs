//! KiCad's demo boards.

use std::{
    fs,
    path::{Path, PathBuf},
};

use allsmith_kicad_format::testing::kicad;
use tempfile::TempDir;

/// Everything that belongs to a board and is no schematic.
const ENDINGS: [&str; 3] = ["kicad_pcb", "kicad_pro", "kicad_dru"];

/// Copies in a folder of their own, because KiCad writes into the folder of a board that it opens.
pub struct Demos {
    _folder: TempDir,
    pub boards: Vec<PathBuf>,
}

impl Demos {
    pub fn copied() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let mut boards = Vec::new();
        for (index, board) in boards_below(&kicad().join("share/kicad/demos")).iter().enumerate() {
            let copy = folder.path().join(index.to_string()).join(board.file_name().unwrap());
            fs::create_dir(copy.parent().unwrap()).unwrap();
            for ending in ENDINGS.iter().filter(|ending| board.with_extension(ending).is_file()) {
                fs::copy(board.with_extension(ending), copy.with_extension(ending)).unwrap();
            }
            boards.push(copy);
        }
        Self { _folder: folder, boards }
    }

    pub fn named(&self, names: &[&str]) -> Vec<PathBuf> {
        let find = |name: &&str| self.boards.iter().find(|board| board.file_stem().is_some_and(|stem| stem == *name));
        names.iter().map(|name| find(name).expect("KiCad has this demo board").clone()).collect()
    }
}

fn boards_below(folder: &Path) -> Vec<PathBuf> {
    let mut boards = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            boards.extend(boards_below(&path));
        } else if path.extension().is_some_and(|ending| ending == ENDINGS[0]) {
            boards.push(path);
        }
    }
    boards.sort();
    boards
}
