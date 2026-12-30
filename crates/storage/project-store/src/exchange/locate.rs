//! Turns a requested path into the real one, following every link on the way.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use super::requested_path::{check_unconfined, leads_to_known_volume, resolve_confined};
use crate::{
    ExportScope, StoreError,
    folder::ProjectFolder,
    layout::{self, SCRATCH_FOLDER},
};

/// As many as Windows follows in one path.
const MAX_LINKS: usize = 63;

pub struct ExportTarget {
    pub path: PathBuf,
    /// On the same volume as `path`.
    pub scratch: PathBuf,
}

/// Creates missing folders inside the project, never elsewhere.
pub fn export_target(folder: &ProjectFolder, path: &Path, scope: ExportScope) -> Result<ExportTarget, StoreError> {
    let target = export_path(folder, path, scope)?;
    let scratch = match scope {
        ExportScope::ProjectOnly => {
            create_parent(folder, path, target.parent().ok_or_else(|| outside(path))?)?;
            folder.ensure_folder(SCRATCH_FOLDER)?
        }
        ExportScope::Anywhere => target.parent().unwrap_or(&target).to_owned(),
    };
    Ok(ExportTarget { path: target, scratch })
}

/// Where an export goes. Creates nothing.
pub fn export_path(folder: &ProjectFolder, path: &Path, scope: ExportScope) -> Result<PathBuf, StoreError> {
    if scope == ExportScope::Anywhere {
        return locate_unconfined(folder, path);
    }
    let target = locate_confined(folder, path)?;
    let relative = target.strip_prefix(folder.root()).map_err(|_| outside(path))?;
    let first = relative.components().next().ok_or_else(|| outside(path))?;
    if layout::is_reserved_entry(&first.as_os_str().to_string_lossy()) {
        return Err(outside(path));
    }
    Ok(target)
}

pub fn import_source(folder: &ProjectFolder, path: &Path, scope: ExportScope) -> Result<PathBuf, StoreError> {
    match scope {
        ExportScope::ProjectOnly => locate_confined(folder, path),
        ExportScope::Anywhere => locate_unconfined(folder, path),
    }
}

/// Where a path leads that somebody gives who may only read what lies in this folder.
pub fn locate_inside(folder: &Path, path: &Path) -> Result<PathBuf, StoreError> {
    locate_confined(&ProjectFolder::open(folder)?, path)
}

fn locate_confined(folder: &ProjectFolder, path: &Path) -> Result<PathBuf, StoreError> {
    let requested = resolve_confined(folder.root(), path).ok_or_else(|| outside(path))?;
    let real = match follow_links(folder.root(), &requested) {
        Ok(real) => real,
        // Details about a place outside the project are not the caller's business.
        Err(error) if error.kind() == io::ErrorKind::NotFound || !requested.starts_with(folder.root()) => {
            tracing::debug!(%error, "refused a path that leads nowhere");
            return Err(outside(path));
        }
        Err(source) => return Err(folder.io_error(&requested, source)),
    };
    if real != folder.root() && real.starts_with(folder.root()) { Ok(real) } else { Err(outside(path)) }
}

fn locate_unconfined(folder: &ProjectFolder, path: &Path) -> Result<PathBuf, StoreError> {
    let io_error = |source| StoreError::Io { path: path.display().to_string(), source };
    check_unconfined(path).map_err(|reason| io_error(io::Error::new(io::ErrorKind::InvalidFilename, reason)))?;
    let absolute = std::path::absolute(folder.root().join(path)).map_err(io_error)?;
    let (Some(parent), Some(name)) = (absolute.parent(), absolute.file_name()) else {
        return Err(io_error(io::ErrorKind::InvalidFilename.into()));
    };
    Ok(fs::canonicalize(parent).map_err(io_error)?.join(name))
}

/// No link is left in the result. Fails with `NotFound` for a link to another computer and for links that lead
/// in a circle.
///
/// Goes link by link, because Windows contacts the server behind a link, with the user's credentials, as soon
/// as a path leads through it.
fn follow_links(root: &Path, path: &Path) -> io::Result<PathBuf> {
    let mut path = path.to_owned();
    for _ in 0..=MAX_LINKS {
        let Some(link) = first_link(root, &path)? else { return resolve_existing(&path) };
        let target = fs::read_link(link)?;
        if !leads_to_known_volume(root, &target) {
            break;
        }
        let mut next = link.parent().unwrap_or(link).join(target);
        next.extend(path.strip_prefix(link).map_err(io::Error::other)?);
        path = std::path::absolute(next)?;
    }
    Err(io::ErrorKind::NotFound.into())
}

/// The topmost link on the way to `path`, or on the way there from `root` when `path` is below it.
fn first_link<'a>(root: &Path, path: &'a Path) -> io::Result<Option<&'a Path>> {
    let places: Vec<&Path> = path.ancestors().take_while(|place| *place != root).collect();
    for place in places.into_iter().rev() {
        match fs::symlink_metadata(place) {
            Ok(metadata) if metadata.is_symlink() => return Ok(Some(place)),
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => break,
            Err(error) => return Err(error),
        }
    }
    Ok(None)
}

/// Gives the names that exist the form in which the disk has them.
fn resolve_existing(path: &Path) -> io::Result<PathBuf> {
    for existing in path.ancestors() {
        match fs::symlink_metadata(existing) {
            Ok(_) => {
                let mut real = fs::canonicalize(existing)?;
                real.extend(path.strip_prefix(existing).map_err(io::Error::other)?);
                return Ok(real);
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::ErrorKind::NotFound.into())
}

fn create_parent(folder: &ProjectFolder, path: &Path, parent: &Path) -> Result<(), StoreError> {
    fs::create_dir_all(parent).map_err(|source| folder.io_error(parent, source))?;
    // Someone may have put a link there since the path was checked.
    let real = fs::canonicalize(parent).map_err(|source| folder.io_error(parent, source))?;
    if real == parent { Ok(()) } else { Err(outside(path)) }
}

fn outside(path: &Path) -> StoreError {
    StoreError::OutsideProject { path: path.display().to_string() }
}
