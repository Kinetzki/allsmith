//! The 3D shapes of an installed KiCad. They are only read, and nothing beside them is (D36).

use std::{
    cmp::Reverse,
    env,
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

use thiserror::Error;

const MAX_BYTES: u64 = 200 * 1024 * 1024;
/// What Windows gives another meaning than that of a character in a name.
const SPECIAL: &str = ":*?\"<>|";

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ShapeError {
    #[error("KiCad's folder of 3D shapes was not found")]
    NoFolder,
    #[error("KiCad has no 3D shape {name}")]
    NotFound { name: String },
    #[error("KiCad's 3D shape {name} cannot be read: {reason}")]
    Unreadable { name: String, reason: String },
}

/// Looks for its folders at every call, so KiCad can be installed at any time.
#[derive(Debug, Clone)]
pub struct KicadShapes {
    place: Place,
}

#[derive(Debug, Clone)]
enum Place {
    Given(PathBuf),
    Installed { programs: Vec<PathBuf> },
}

impl KicadShapes {
    /// Takes them from this folder, which holds folders such as `Resistor_SMD.3dshapes`.
    pub fn from_folder(folder: PathBuf) -> Self {
        Self { place: Place::Given(folder) }
    }

    /// Takes them from where KiCad's installer puts them, for this user or for all (A150).
    pub fn installed() -> Self {
        let bases = [("LOCALAPPDATA", "Programs"), ("ProgramFiles", "")];
        let programs =
            bases.into_iter().filter_map(|(base, folder)| Some(PathBuf::from(env::var_os(base)?).join(folder)));
        Self::installed_in(programs.collect())
    }

    /// The same for other folders of programs. Every version in them is asked, the newest one first.
    pub fn installed_in(programs: Vec<PathBuf>) -> Self {
        Self { place: Place::Installed { programs } }
    }

    /// The STEP file of a shape, called as footprints call it: by its folder and file within KiCad's folder. The name
    /// of a VRML file stands for the STEP file beside it (A149).
    pub fn step(&self, name: &str) -> Result<Vec<u8>, ShapeError> {
        let folders = self.folders();
        if folders.is_empty() {
            return Err(ShapeError::NoFolder);
        }
        let not_found = || ShapeError::NotFound { name: name.to_owned() };
        let candidates = candidates(name).ok_or_else(not_found)?;
        for folder in folders {
            for candidate in &candidates {
                match read(&folder, candidate) {
                    Ok(Some(file)) => return Ok(file),
                    Ok(None) => {}
                    Err(error) => {
                        return Err(ShapeError::Unreadable { name: name.to_owned(), reason: error.to_string() });
                    }
                }
            }
        }
        Err(not_found())
    }

    /// Tells of any number of shapes whether their STEP files are there, and looks for the folders only once.
    pub(crate) fn lookup(&self) -> impl Fn(&str) -> bool + use<> {
        let folders = self.folders();
        move |name| {
            let candidates = candidates(name).unwrap_or_default();
            let is_there = |folder: &PathBuf| candidates.iter().any(|path| matches!(find(folder, path), Ok(Some(_))));
            folders.iter().any(is_there)
        }
    }

    /// Free of links.
    fn folders(&self) -> Vec<PathBuf> {
        let folders = match &self.place {
            Place::Given(folder) => vec![folder.clone()],
            Place::Installed { programs } => {
                let mut versions: Vec<_> =
                    programs.iter().flat_map(|programs| versions(&programs.join("KiCad"))).collect();
                versions.sort_by_key(|(version, _)| Reverse(version.clone()));
                versions.into_iter().map(|(_, folder)| folder.join("share/kicad/3dmodels")).collect()
            }
        };
        folders.iter().filter_map(|folder| fs::canonicalize(folder).ok()).filter(|folder| folder.is_dir()).collect()
    }
}

/// The folders that are called like a version, such as `10.0`.
fn versions(kicad: &Path) -> Vec<(Vec<u32>, PathBuf)> {
    let Ok(entries) = fs::read_dir(kicad) else { return Vec::new() };
    let version = |entry: fs::DirEntry| {
        let numbers: Result<Vec<u32>, _> = entry.file_name().to_str()?.split('.').map(str::parse).collect();
        Some((numbers.ok()?, entry.path()))
    };
    entries.flatten().filter_map(version).collect()
}

/// The paths that a name can mean, from the folder on. `None` for a name that leads elsewhere or means no STEP file.
fn candidates(name: &str) -> Option<Vec<PathBuf>> {
    let parts: Vec<&str> = name.split(['/', '\\']).collect();
    if !parts.iter().all(|part| is_plain(part)) {
        return None;
    }
    let path: PathBuf = parts.iter().collect();
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "step" | "stp" => Some(vec![path]),
        "wrl" => Some(["step", "stp"].map(|ending| path.with_extension(ending)).into()),
        _ => None,
    }
}

/// Windows passes over dots and spaces at the end, so that `.. ` would be the folder above.
fn is_plain(name: &str) -> bool {
    let is_special = |character: char| character.is_control() || SPECIAL.contains(character);
    !name.is_empty() && !name.ends_with(['.', ' ']) && !name.contains(is_special)
}

/// `None` when there is no such file, or when a link leads out of the folder.
fn find(folder: &Path, path: &Path) -> io::Result<Option<PathBuf>> {
    let file = match fs::canonicalize(folder.join(path)) {
        Ok(file) => file,
        Err(error) if matches!(error.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory) => {
            return Ok(None);
        }
        Err(error) => return Err(error),
    };
    Ok(Some(file).filter(|file| file.starts_with(folder) && file.is_file()))
}

fn read(folder: &Path, path: &Path) -> io::Result<Option<Vec<u8>>> {
    let Some(file) = find(folder, path)? else { return Ok(None) };
    let mut contents = Vec::new();
    File::open(&file)?.take(MAX_BYTES + 1).read_to_end(&mut contents)?;
    if contents.len() as u64 > MAX_BYTES {
        return Err(io::Error::new(io::ErrorKind::FileTooLarge, "it is over 200 MB"));
    }
    Ok(Some(contents))
}
