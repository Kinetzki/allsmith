//! The files of 3D shapes that came from elsewhere. They stay with the footprints that name them (A584).

use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io,
    path::{Path, PathBuf},
};

use allsmith_electronics_model::{ComponentModel, Footprint};
use allsmith_kicad_format::{OtherShape, ShapeFolder, shape_file_names};

use super::{
    models,
    writing::{fill, forget},
};
use crate::{KicadShapes, ShapeError};

/// Inside the folder of the library.
const FOLDER: &str = "Own.3dshapes";

/// A footprint of the library, and the shapes that it names in the folder of the library.
pub struct OwnFootprint {
    footprint: Footprint,
    shapes: Vec<OwnShape>,
}

struct OwnShape {
    /// Inside the folder of the library, with `/`.
    file: String,
    shape: OtherShape,
}

impl OwnFootprint {
    pub fn new(folder: &Path, footprint: Footprint, shapes: Vec<OtherShape>) -> Self {
        let own = |shape: OtherShape| {
            let file = models::inside(folder, Path::new(&shape.path), FOLDER)?;
            Some(OwnShape { file: file.to_str()?.replace('\\', "/"), shape })
        };
        Self { footprint, shapes: shapes.into_iter().filter_map(own).collect() }
    }

    /// With those of its shapes whose files are there now. A project would otherwise get a shape that nobody has.
    pub fn with_shapes(&self, folder: &Path) -> Footprint {
        let mut footprint = self.footprint.clone();
        let is_there = KicadShapes::from_folder(folder.to_owned()).lookup();
        for (before, own) in self.shapes.iter().filter(|own| is_there(&own.file)).enumerate() {
            footprint.models.insert(own.shape.after + before, own.shape.shape.clone());
        }
        footprint
    }

    /// The file of one of its shapes.
    pub fn file(&self, folder: &Path, shape: &ComponentModel) -> Result<Vec<u8>, String> {
        let is_it = |own: &&OwnShape| own.shape.shape.file == shape.file && own.shape.shape.place() == shape.place();
        let own = self.shapes.iter().find(is_it).ok_or("the footprint has no such 3D shape")?;
        KicadShapes::from_folder(folder.to_owned()).step(&own.file).map_err(|error| match error {
            ShapeError::Unreadable { reason, .. } => format!("its 3D shape {}: {reason}", own.file),
            ShapeError::NoFolder | ShapeError::NotFound { .. } => format!("its 3D shape {} is gone", own.file),
        })
    }
}

/// Files on their way into the library. Unless they are kept, they are taken away again.
pub struct NewShapes<'s> {
    /// What the footprint has to know about them.
    pub folder: ShapeFolder,
    missing: Vec<(PathBuf, &'s [u8])>,
    written: Vec<PathBuf>,
}

impl<'s> NewShapes<'s> {
    /// Finds a name for each. A file that lies there already is used again, and one with another content stays as it is,
    /// because footprints and boards can name it.
    pub fn of(library: &Path, footprint: &Footprint, files: &'s BTreeMap<String, Vec<u8>>) -> io::Result<Self> {
        let path = library.join(FOLDER);
        let folder = ShapeFolder { path: models::for_kicad(library, FOLDER), files: BTreeMap::new() };
        let mut new = Self { folder, missing: Vec::new(), written: Vec::new() };
        for shape in footprint.models.iter().filter(|shape| shape.is_from_file()) {
            let Some((copy, file)) = shape.copy.as_ref().and_then(|copy| files.get_key_value(copy)) else { continue };
            if new.folder.files.contains_key(copy) {
                continue;
            }
            for name in shape_file_names(&shape.file) {
                let place = path.join(&name);
                let is_taken = |(other, _): &(PathBuf, _)| other.as_os_str().eq_ignore_ascii_case(&place);
                match content(&place, file)? {
                    Content::Nothing if new.missing.iter().any(is_taken) => {}
                    Content::Other => {}
                    found => {
                        if matches!(found, Content::Nothing) {
                            new.missing.push((place, file));
                        }
                        new.folder.files.insert(copy.clone(), name);
                        break;
                    }
                }
            }
        }
        Ok(new)
    }

    pub fn write(&mut self) -> io::Result<()> {
        for (path, content) in self.missing.drain(..) {
            fs::create_dir_all(path.parent().unwrap_or(&path))?;
            let file = OpenOptions::new().write(true).create_new(true).open(&path)?;
            self.written.push(path);
            fill(file, content)?;
        }
        Ok(())
    }

    pub fn keep(mut self) {
        self.written.clear();
    }
}

impl Drop for NewShapes<'_> {
    fn drop(&mut self) {
        self.written.iter().for_each(|path| forget(path));
    }
}

enum Content {
    Nothing,
    Same,
    Other,
}

fn content(path: &Path, wanted: &[u8]) -> io::Result<Content> {
    let about = match fs::metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Content::Nothing),
        about => about?,
    };
    let is_same = about.is_file() && about.len() == wanted.len() as u64 && fs::read(path)? == wanted;
    Ok(if is_same { Content::Same } else { Content::Other })
}
