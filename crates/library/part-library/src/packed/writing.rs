use std::io;

use thiserror::Error;

use super::{
    FORMAT, Index, Item, Library, MARK, ModelFile,
    compressed::pack,
    index::{Block, Outline, Place},
};

/// Of text in one block. Smaller ones repeat more, larger ones make a single part slower to read.
const BLOCK_BYTES: usize = 256 * 1024;

pub struct NewLibrary {
    pub name: String,
    pub items: Vec<NewItem>,
}

pub struct NewItem {
    pub name: String,
    pub description: String,
    pub keywords: String,
    pub pins: u32,
    /// The item of the same library that this one is derived from.
    pub parent: Option<String>,
    pub outline: Option<Outline>,
    pub text: String,
}

/// A file with simulation models. Its name goes with the ending.
pub struct NewModelFile {
    pub name: String,
    pub text: String,
}

#[derive(Debug, Error)]
pub enum WriteError {
    #[error("there are two libraries called `{0}`")]
    LibraryTwice(String),
    #[error("{library}: there are two items called `{item}`")]
    ItemTwice { library: String, item: String },
    #[error("{library}: `{parent}`, which `{item}` is derived from, is missing")]
    NoParent { library: String, item: String, parent: String },
    #[error("the library is too large")]
    TooLarge(#[from] std::num::TryFromIntError),
    #[error(transparent)]
    Packing(#[from] io::Error),
    #[error(transparent)]
    Index(#[from] rmp_serde::encode::Error),
}

/// The bytes of the file. The order in which the libraries, items and files come makes no difference.
pub fn write(
    symbols: Vec<NewLibrary>,
    footprints: Vec<NewLibrary>,
    mut model_files: Vec<NewModelFile>,
) -> Result<Vec<u8>, WriteError> {
    let mut blocks = Blocks::default();
    let symbols = shelved(symbols, &mut blocks)?;
    let footprints = shelved(footprints, &mut blocks)?;
    model_files.sort_by(|a, b| a.name.cmp(&b.name));
    let model_files =
        model_files.into_iter().map(|file| Ok(ModelFile { place: blocks.add(&file.text)?, name: file.name }));
    let model_files = model_files.collect::<Result<_, WriteError>>()?;
    blocks.close()?;
    let index = rmp_serde::to_vec(&Index { symbols, footprints, model_files, blocks: blocks.sizes })?;
    let packed = pack(&index)?;
    let mut file = MARK.to_vec();
    for number in [FORMAT, u32::try_from(packed.len())?, u32::try_from(index.len())?] {
        file.extend(number.to_le_bytes());
    }
    file.extend(packed);
    file.extend(blocks.packed);
    Ok(file)
}

fn shelved(mut libraries: Vec<NewLibrary>, blocks: &mut Blocks) -> Result<Vec<Library>, WriteError> {
    libraries.sort_by(|a, b| a.name.cmp(&b.name));
    if let Some([one, _]) = libraries.array_windows().find(|[one, next]| one.name == next.name) {
        return Err(WriteError::LibraryTwice(one.name.clone()));
    }
    libraries.into_iter().map(|library| shelve(library, blocks)).collect()
}

fn shelve(mut library: NewLibrary, blocks: &mut Blocks) -> Result<Library, WriteError> {
    library.items.sort_by(|a, b| a.name.cmp(&b.name));
    let names: Vec<String> = library.items.iter().map(|item| item.name.clone()).collect();
    if let Some([item, _]) = names.array_windows().find(|[one, next]| one == next) {
        return Err(WriteError::ItemTwice { library: library.name, item: item.clone() });
    }
    let mut items = Vec::with_capacity(names.len());
    for item in library.items {
        let parent = match item.parent {
            None => None,
            Some(parent) => match names.binary_search(&parent) {
                Ok(at) => Some(u32::try_from(at)?),
                Err(_) => return Err(WriteError::NoParent { library: library.name, item: item.name, parent }),
            },
        };
        items.push(Item {
            name: item.name,
            description: item.description,
            keywords: item.keywords,
            pins: item.pins,
            parent,
            outline: item.outline,
            place: blocks.add(&item.text)?,
        });
    }
    Ok(Library { name: library.name, items })
}

#[derive(Default)]
struct Blocks {
    /// All blocks that are complete, one after the other.
    packed: Vec<u8>,
    sizes: Vec<Block>,
    open: Vec<u8>,
}

impl Blocks {
    /// A text is never split, so one that is longer than a block has a block for itself.
    fn add(&mut self, text: &str) -> Result<Place, WriteError> {
        if self.open.len() + text.len() > BLOCK_BYTES {
            self.close()?;
        }
        let place = Place {
            block: u32::try_from(self.sizes.len())?,
            start: u32::try_from(self.open.len())?,
            length: u32::try_from(text.len())?,
        };
        self.open.extend(text.as_bytes());
        Ok(place)
    }

    fn close(&mut self) -> Result<(), WriteError> {
        if self.open.is_empty() {
            return Ok(());
        }
        let packed = pack(&self.open)?;
        self.sizes.push(Block { packed: u32::try_from(packed.len())?, unpacked: u32::try_from(self.open.len())? });
        self.packed.extend(packed);
        self.open.clear();
        Ok(())
    }
}
