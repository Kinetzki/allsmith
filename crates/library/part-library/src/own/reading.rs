//! Reads the files of the own library. One that cannot be read does not hide the others (A148).

use std::{collections::BTreeMap, fs, path::Path};

use allsmith_electronics_model::{Footprint, LibraryRef, Symbol};
use allsmith_kicad_format::{
    KicadError, LibraryPart, MAX_BYTES, Source, SymbolSimulation, read_footprint, read_symbol_files,
};

use super::{
    Contents, Parts, SkippedFile,
    files::{Found, FoundFile, FoundLibrary, name_in},
    shapes::OwnFootprint,
};
use crate::{
    PartKind,
    library::reason,
    packed::{Item, Library, Place},
    packing::count_numbers,
    search::Catalog,
};

impl Contents {
    pub fn read(folder: &Path, found: &Found) -> Self {
        let mut skipped = Skipped { folder, files: found.skipped.clone() };
        let (mut symbols, mut footprints) = (Parts::default(), Parts::default());
        for FoundLibrary { kind, name, files } in &found.libraries {
            match kind {
                PartKind::Symbol => symbols.add(name, read_symbols(name, files, &mut skipped)),
                PartKind::Footprint => footprints.add(name, read_footprints(name, files, &mut skipped)),
            }
        }
        Self { symbols: symbols.ready(), footprints: footprints.ready(), skipped: skipped.files }
    }
}

/// A part with what a search shows and finds.
struct Read<T> {
    item: Item,
    part: T,
}

impl<T> Parts<T> {
    fn add(&mut self, library: &str, read: Vec<Read<T>>) {
        let mut items = Vec::with_capacity(read.len());
        for Read { item, part } in read {
            self.parts.insert(LibraryRef::new(library, &item.name), part);
            items.push(item);
        }
        self.libraries.push(Library { name: library.to_owned(), items });
    }

    fn ready(self) -> Self {
        Self { catalog: Catalog::new(&self.libraries), ..self }
    }
}

fn read_symbols(
    library: &str,
    files: &[FoundFile],
    skipped: &mut Skipped<'_>,
) -> Vec<Read<(Symbol, SymbolSimulation)>> {
    let texts: Vec<(String, String)> = files.iter().filter_map(|file| skipped.text(file)).collect();
    let sources: Vec<Source<'_>> = texts.iter().map(|(file, text)| Source { file, text }).collect();
    let mut read = BTreeMap::new();
    for symbol in read_symbol_files(&sources) {
        let LibraryPart { part, keywords, simulation, .. } = match symbol {
            Ok(reading) => reading.item,
            Err(error) => {
                skipped.unreadable(&error);
                continue;
            }
        };
        let pins = count_numbers(part.pins().map(|pin| &pin.number));
        let item = item(&part.name, &part.description, keywords, pins);
        let part = Symbol { source: Some(LibraryRef::new(library, &part.name)), ..part };
        read.insert(part.name.clone(), Read { item, part: (part, simulation) });
    }
    read.into_values().collect()
}

/// KiCad knows a footprint by the name of its file, whatever name stands in it.
fn read_footprints(library: &str, files: &[FoundFile], skipped: &mut Skipped<'_>) -> Vec<Read<OwnFootprint>> {
    let read = files.iter().filter_map(|found| {
        let (file, text) = skipped.text(found)?;
        let read = read_footprint(Source { file: &file, text: &text });
        let read = read.map_err(|error| skipped.unreadable(&error)).ok()?;
        let LibraryPart { part, keywords, other_shapes, .. } = read.item;
        let name = found.path.file_stem()?.to_string_lossy().into_owned();
        let pads = count_numbers(part.pads.iter().map(|pad| &pad.number));
        let item = item(&name, &part.description, keywords, pads);
        let part = Footprint { source: Some(LibraryRef::new(library, &name)), name, ..part };
        Some(Read { item, part: OwnFootprint::new(skipped.folder, part, other_shapes) })
    });
    read.collect()
}

/// Its text is not in the packed file, so its place there means nothing.
fn item(name: &str, description: &str, keywords: String, pins: u32) -> Item {
    let (name, description) = (name.to_owned(), description.to_owned());
    let place = Place { block: 0, start: 0, length: 0 };
    Item { name, description, keywords, pins, outline: None, parent: None, place }
}

/// Keeps account of what is wrong with which file.
struct Skipped<'a> {
    folder: &'a Path,
    files: Vec<SkippedFile>,
}

impl Skipped<'_> {
    /// Its name in errors, and what is in it.
    fn text(&mut self, file: &FoundFile) -> Option<(String, String)> {
        let name = name_in(self.folder, &file.path);
        let text = if file.length > MAX_BYTES as u64 {
            Err(format!("it is larger than {} MB", MAX_BYTES / 1_000_000))
        } else {
            fs::read_to_string(&file.path).map_err(|error| error.to_string())
        };
        match text {
            Ok(text) => Some((name, text)),
            Err(reason) => {
                self.files.push(SkippedFile { file: name, reason });
                None
            }
        }
    }

    fn unreadable(&mut self, error: &KicadError) {
        let (KicadError::Unreadable { file, .. } | KicadError::Version { file, .. }) = error;
        self.files.push(SkippedFile { file: file.clone(), reason: reason(error) });
    }
}
