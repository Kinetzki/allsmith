//! A folder of files that goes out as a whole, such as a KiCad project.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, DirEntry, File},
    io::{self, BufReader, Read},
    path::Path,
};

use serde::{Deserialize, Serialize};

use super::{
    file_name,
    locate::ExportTarget,
    write::{Existing, refuse_new_links},
};
use crate::{digest, disk::Disk, repository::FolderFiles};

/// Goes into every folder and says what was written. It tells our files from those that another program has added or
/// changed since.
const RECORD: &str = "allsmith-export.json";
const MAX_RECORD_BYTES: u64 = 10 * 1024 * 1024;
/// More names than these help nobody.
const NAMED_FILES: usize = 5;

#[derive(Default, Serialize, Deserialize)]
struct Record {
    /// From the path to the digest of the content.
    files: BTreeMap<String, String>,
}

#[derive(Debug)]
pub enum FolderError {
    Exists,
    /// Some of the files that another program has added or changed.
    Foreign(Vec<String>),
    Io(io::Error),
}

impl From<io::Error> for FolderError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// The folder appears complete or not at all. An existing one is replaced only when that is asked for, and never when
/// something else has written into it. An empty one counts as new.
///
/// A crash in the moment between moving the old folder away and the new one in leaves both beside the target.
pub fn write_folder(
    disk: &dyn Disk,
    target: &ExportTarget,
    files: &FolderFiles,
    existing: Existing,
) -> Result<(), FolderError> {
    let ExportTarget { path: target, scratch } = target;
    check_names(files)?;
    is_replaced(target, existing)?;
    let work = tempfile::Builder::new().prefix(".allsmith-").suffix(".tmp").tempdir_in(scratch)?;
    let [new, old] = ["new", "old"].map(|name| work.path().join(name));
    write_files(disk, &new, files)?;

    // Writing takes a while, in which the other program can save.
    let is_there = is_replaced(target, existing)?;
    refuse_new_links(target)?;
    if is_there {
        disk.rename(target, &old)?;
    }
    if let Err(error) = disk.rename(&new, target) {
        if is_there && let Err(second) = disk.rename(&old, target) {
            let kept = work.keep();
            tracing::error!(%second, "an exported folder could not be put back");
            let message = format!("{error}; what was there is now in {}", kept.display());
            return Err(io::Error::new(error.kind(), message).into());
        }
        return Err(error.into());
    }
    if let Err(error) = work.close() {
        tracing::warn!(%error, "could not remove what an export has replaced");
    }
    Ok(())
}

/// Windows takes two names that differ in case for one file.
fn check_names(files: &FolderFiles) -> io::Result<()> {
    let refused = |reason| io::Error::new(io::ErrorKind::InvalidFilename, reason);
    let mut seen = BTreeSet::from([RECORD.to_owned()]);
    for path in files.keys() {
        path.split('/').try_for_each(file_name::check).map_err(refused)?;
        if !seen.insert(path.to_lowercase()) {
            return Err(refused("two files have the same name"));
        }
    }
    Ok(())
}

/// Whether there is something that has to make way, or why it may not.
pub fn is_replaced(target: &Path, existing: Existing) -> Result<bool, FolderError> {
    let is_folder = match fs::symlink_metadata(target) {
        Ok(metadata) => metadata.is_dir(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error.into()),
    };
    if is_folder && fs::read_dir(target)?.next().is_none() {
        return Ok(true);
    }
    match existing {
        Existing::Keep => Err(FolderError::Exists),
        Existing::Replace if !is_folder => Err(io::Error::from(io::ErrorKind::NotADirectory).into()),
        Existing::Replace => {
            let foreign = foreign_files(target)?;
            if foreign.is_empty() { Ok(true) } else { Err(FolderError::Foreign(foreign)) }
        }
    }
}

fn foreign_files(folder: &Path) -> io::Result<Vec<String>> {
    let record = read_record(folder)?;
    let mut foreign = Vec::new();
    let mut folders = vec![(String::new(), folder.to_owned())];
    while let Some((prefix, folder)) = folders.pop() {
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            let path = format!("{prefix}{}", entry.file_name().to_string_lossy());
            if entry.file_type()?.is_dir() {
                let inside = path + "/";
                if record.files.keys().any(|file| file.starts_with(&inside)) {
                    folders.push((inside, entry.path()));
                } else {
                    foreign.push(inside);
                }
            } else if path != RECORD && !is_as_written(&entry, record.files.get(&path))? {
                foreign.push(path);
            }
            if foreign.len() == NAMED_FILES {
                return Ok(foreign);
            }
        }
    }
    Ok(foreign)
}

fn is_as_written(entry: &DirEntry, written: Option<&String>) -> io::Result<bool> {
    match written {
        Some(written) if entry.file_type()?.is_file() => Ok(digest::hex(&digest::of_file(&entry.path())?) == *written),
        _ => Ok(false),
    }
}

/// Without a record, or with a damaged one, nothing in the folder counts as ours.
fn read_record(folder: &Path) -> io::Result<Record> {
    let file = match File::open(folder.join(RECORD)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Record::default()),
        file => file?,
    };
    let record = serde_json::from_reader(BufReader::new(file.take(MAX_RECORD_BYTES)));
    Ok(record.unwrap_or_else(|error| {
        tracing::warn!(%error, "the record of an earlier export cannot be read");
        Record::default()
    }))
}

fn write_files(disk: &dyn Disk, folder: &Path, files: &FolderFiles) -> io::Result<()> {
    disk.create_folder(folder)?;
    let mut created = BTreeSet::new();
    for (path, bytes) in files {
        for (end, _) in path.match_indices('/') {
            if created.insert(&path[..end]) {
                disk.create_folder(&folder.join(&path[..end]))?;
            }
        }
        disk.write_file(&folder.join(path), bytes)?;
    }
    let files = files.iter().map(|(path, bytes)| (path.clone(), digest::hex(&digest::of_bytes(bytes))));
    let record = serde_json::to_vec_pretty(&Record { files: files.collect() })?;
    disk.write_file(&folder.join(RECORD), &record)
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;
    use crate::faulty_disk::FaultyDisk;

    fn files(content: &str) -> FolderFiles {
        ["mixer.kicad_pro", "mixer.kicad_sch", "Own.pretty/R.kicad_mod"]
            .map(|path| (path.to_owned(), format!("{content} {path}").into_bytes()))
            .into()
    }

    fn content(folder: &Path) -> Option<FolderFiles> {
        let read = |path: &String| Some((path.clone(), fs::read(folder.join(path)).ok()?));
        files("").keys().map(read).collect()
    }

    /// The target, and the folder in which the export does its work.
    fn exported_once() -> (TempDir, ExportTarget) {
        let outer = TempDir::new().expect("temp folder");
        let root = fs::canonicalize(outer.path()).expect("exists");
        let target = ExportTarget { path: root.join("kicad"), scratch: root.join("scratch") };
        fs::create_dir(&target.scratch).expect("creates");
        write_folder(&FaultyDisk::new(|_| false), &target, &files("old"), Existing::Replace).expect("exports");
        (outer, target)
    }

    fn left_behind(target: &ExportTarget) -> Vec<DirEntry> {
        fs::read_dir(&target.scratch).expect("lists").map(|entry| entry.expect("entry")).collect()
    }

    fn steps() -> usize {
        let (_outer, target) = exported_once();
        let disk = FaultyDisk::new(|_| false);
        write_folder(&disk, &target, &files("new"), Existing::Replace).expect("exports");
        assert_eq!(content(&target.path), Some(files("new")));
        disk.calls()
    }

    #[test]
    fn t_store_11_a_failure_at_any_step_leaves_the_old_folder() {
        for step in 0..steps() {
            let (_outer, target) = exported_once();
            let disk = FaultyDisk::new(move |call| call == step);
            write_folder(&disk, &target, &files("new"), Existing::Replace).expect_err("the disk fails");
            assert_eq!(content(&target.path), Some(files("old")), "step {step}");
            assert!(left_behind(&target).is_empty(), "step {step}");
        }
    }

    #[test]
    fn t_store_11_nothing_is_lost_when_it_cannot_be_put_back() {
        for step in 0..steps() {
            let (_outer, target) = exported_once();
            let disk = FaultyDisk::killed_at(step);
            let error = write_folder(&disk, &target, &files("new"), Existing::Replace).expect_err("the disk fails");
            if content(&target.path) == Some(files("old")) {
                continue;
            }
            assert!(!target.path.exists(), "step {step}");
            let [left] = &left_behind(&target)[..] else { panic!("step {step}") };
            assert_eq!(content(&left.path().join("old")), Some(files("old")), "step {step}");
            let FolderError::Io(error) = error else { panic!("{error:?}") };
            assert!(error.to_string().contains(&*left.file_name().to_string_lossy()), "{error}");
        }
    }
}
