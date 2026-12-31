use std::path::Path;

use allsmith_electronics_model::Footprint;
use allsmith_kicad_format::{LibraryPart, Source, read_footprint, shorten_footprint};

use super::{
    Problems, all, count_numbers,
    folders::{Found, TextFile, list},
};
use crate::{
    packed::{NewItem, NewLibrary},
    similar,
};

pub fn libraries(folder: &Path) -> Result<Vec<NewLibrary>, Problems> {
    let libraries = all(list(folder, "pretty")?.into_iter().map(read_library))?;
    if libraries.is_empty() {
        return Err(Problems::one(format!("{}: there are no footprints", folder.display())));
    }
    Ok(libraries)
}

fn read_library(Found { name, path }: Found) -> Result<NewLibrary, Problems> {
    let items = all(list(&path, "kicad_mod")?.into_iter().map(|file| item(&TextFile::read(file)?)))?;
    Ok(NewLibrary { name, items })
}

fn item(file: &TextFile) -> Result<NewItem, Problems> {
    let source = file.source();
    let LibraryPart { part, keywords, .. } = read_footprint(source)?.item;
    let text = shorten_footprint(source)?;
    let shortened = read_footprint(Source { text: &text, ..source })?.item;
    // The id is new with every reading.
    if part != (Footprint { id: part.id, ..shortened.part }) || keywords != shortened.keywords {
        return Err(Problems::one(format!("{}: the shortened text reads differently", source.file)));
    }
    if part.name != file.name {
        return Err(Problems::one(format!("{}: the footprint in it is called `{}`", source.file, part.name)));
    }
    Ok(NewItem {
        pins: count_numbers(part.pads.iter().map(|pad| &pad.number)),
        outline: similar::outline(&part),
        name: part.name,
        description: part.description,
        keywords,
        parent: None,
        text,
    })
}
