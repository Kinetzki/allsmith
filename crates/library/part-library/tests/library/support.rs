use std::{
    fs,
    path::{Path, PathBuf},
};

use allsmith_part_library::{
    KicadShapes, PartKind, PartLibrary, PartSource, Places, Query, SearchPage,
    packing::{Packing, Problems, pack},
};
use tempfile::TempDir;

/// How many symbols `many_symbols` makes.
pub const MANY: usize = 400;

/// Folders like those of KiCad, and the library that is packed from them.
pub struct Kicad {
    folder: TempDir,
}

impl Kicad {
    pub fn new() -> Self {
        let kicad = Self { folder: tempfile::tempdir().unwrap() };
        for folder in [kicad.symbols(), kicad.footprints()] {
            fs::create_dir(folder).unwrap();
        }
        kicad
    }

    pub fn symbols(&self) -> PathBuf {
        self.folder.path().join("symbols")
    }

    pub fn footprints(&self) -> PathBuf {
        self.folder.path().join("footprints")
    }

    pub fn packed(&self) -> PathBuf {
        self.folder.path().join("kicad.parts")
    }

    /// `path` begins with `symbols`, `footprints` or `own`.
    pub fn write(&self, path: &str, text: &str) {
        let path = self.folder.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    pub fn pack(&self) -> Result<Packing, Problems> {
        pack(&self.symbols(), &self.footprints())
    }

    pub fn library(&self) -> PartLibrary {
        fs::write(self.packed(), self.pack().unwrap().file).unwrap();
        open(&self.packed())
    }

    /// The same together with the user's own library, in the folder `own`.
    pub fn library_and_own(&self) -> PartLibrary {
        fs::write(self.packed(), self.pack().unwrap().file).unwrap();
        PartLibrary::new(Places { own: Some(self.folder.path().join("own")), ..places(&self.packed()) })
    }
}

pub fn open(file: &Path) -> PartLibrary {
    PartLibrary::new(places(file))
}

pub fn places(shipped: &Path) -> Places {
    Places { shipped: shipped.to_path_buf(), own: None, shapes: KicadShapes::installed_in(Vec::new()) }
}

/// A library of KiCad with these symbols.
pub fn symbols_file(symbols: &str) -> String {
    format!("(kicad_symbol_lib (version 20251024) (generator \"test\")\n{symbols})")
}

pub fn symbol(name: &str, description: &str, keywords: &str, pins: &[&str]) -> String {
    let pin = |number: &&str| {
        format!("(pin passive line (at 0 0 0) (length 2.54) (name \"P{number}\") (number \"{number}\"))")
    };
    let pins: String = pins.iter().map(pin).collect();
    format!(
        "(symbol \"{name}\" (property \"Description\" \"{description}\") (property \"ki_keywords\" \"{keywords}\")
            (symbol \"{name}_1_1\" {pins}))"
    )
}

/// `S000`, `S001` and so on, each with the pin 1 and one with its own number. Their texts fill more than one block of
/// the packed file.
pub fn many_symbols() -> String {
    let description = "word ".repeat(200);
    let one = |number: usize| symbol(&format!("S{number:03}"), &description, "", &["1", &number.to_string()]);
    (0..MANY).map(one).collect()
}

pub fn footprint(name: &str, description: &str, pads: &[&str]) -> String {
    let pad = |number: &&str| format!("(pad \"{number}\" smd rect (at 1 2) (size 1 1) (layers \"F.Cu\"))");
    let pads: String = pads.iter().map(pad).collect();
    format!("(footprint \"{name}\" (version 20260206) (generator \"test\") (descr \"{description}\") {pads})")
}

pub fn find(library: &impl PartSource, kind: PartKind, text: &str, page: u32) -> SearchPage {
    library.search(&Query { kind, text: text.to_owned(), page }).unwrap()
}

pub fn names(page: &SearchPage) -> Vec<String> {
    page.entries.iter().map(|entry| entry.name.to_string()).collect()
}
