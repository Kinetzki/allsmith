use std::{fs, io, path::PathBuf};

use super::frame;
use crate::{
    StoreError,
    baseline::Baseline,
    disk::Disk,
    folder::ProjectFolder,
    layout::{self, JOURNAL_FILE},
    read::check_size,
};

/// Caps the memory that reading a journal takes.
const MAX_JOURNAL_BYTES: u64 = 1024 * 1024 * 1024;

/// The record of unsaved work, kept in the project's private folder. It starts with the digests of the saved
/// files, because its entries fit no others.
pub struct Journal {
    path: PathBuf,
    /// Where the last whole entry ends, once known.
    end: Option<u64>,
}

struct Contents {
    entries: Vec<String>,
    end: u64,
}

impl Journal {
    pub fn new(folder: &ProjectFolder) -> Self {
        Self { path: folder.path(JOURNAL_FILE), end: None }
    }

    /// Fails with `ExternalChange` when the entries build on other files than `saved`. Without it they are read
    /// whatever they build on, and later ones follow them.
    pub fn read(&mut self, saved: Option<&Baseline>) -> Result<Vec<String>, StoreError> {
        let Contents { entries, end } = self.contents(saved)?;
        self.end = Some(end);
        Ok(entries)
    }

    /// Fails once when known entries are gone. The next one then starts a new journal.
    pub fn append(&mut self, disk: &dyn Disk, saved: &Baseline, entry: &str) -> Result<(), StoreError> {
        check_size(entry.len() as u64, JOURNAL_FILE)?;
        let end = match self.end {
            Some(end) if self.length()? < end => {
                self.end = Some(0);
                return Err(lost());
            }
            Some(end) => end,
            None => self.contents(Some(saved))?.end,
        };
        let mut frames = Vec::new();
        if end == 0 {
            let base = serde_json::to_string(saved).map_err(|error| io_error(io::Error::other(error)))?;
            frames = frame::encode(&base).ok_or_else(too_large)?;
        }
        frames.extend(frame::encode(entry).ok_or_else(too_large)?);
        let next_end = end + frames.len() as u64;
        if next_end > MAX_JOURNAL_BYTES {
            return Err(too_large());
        }
        self.end = Some(end);
        if let Err(source) = disk.write_from(&self.path, end, &frames) {
            // The entry may be there all the same, and nobody expects it after this error.
            if let Err(error) = disk.write_from(&self.path, end, &[]) {
                tracing::warn!(%error, "could not take back a failed journal entry");
            }
            return Err(io_error(source));
        }
        self.end = Some(next_end);
        Ok(())
    }

    pub fn clear(&mut self, disk: &dyn Disk) -> Result<(), StoreError> {
        // Emptied rather than deleted, because a deletion cannot be synced on Windows.
        if self.path.try_exists().map_err(io_error)? {
            disk.write_from(&self.path, 0, &[]).map_err(io_error)?;
        }
        self.end = Some(0);
        Ok(())
    }

    pub fn is_empty(&self) -> Result<bool, StoreError> {
        Ok(self.length()? == 0)
    }

    fn contents(&self, saved: Option<&Baseline>) -> Result<Contents, StoreError> {
        if self.length()? > MAX_JOURNAL_BYTES {
            return Err(too_large());
        }
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(io_error(error)),
        };
        let known: &[u8] = match self.end {
            Some(end) => bytes.get(..end as usize).ok_or_else(lost)?,
            None => &bytes,
        };
        let decoded = frame::decode(known).map_err(|damaged| match damaged.after_entries {
            0 => corrupt("its beginning cannot be read, but entries follow"),
            entry => corrupt(format!("entry {entry} cannot be read, but more entries follow")),
        })?;
        let mut frames = decoded.entries.into_iter();
        let Some(base) = frames.next() else { return Ok(Contents { entries: Vec::new(), end: 0 }) };
        let base = parse_base(&base)?;
        let entries: Vec<String> = frames.collect();
        if entries.is_empty() {
            return Ok(Contents { entries, end: 0 });
        }
        let paths = saved.map(|saved| base.differences(saved)).unwrap_or_default();
        if !paths.is_empty() {
            return Err(StoreError::ExternalChange { paths });
        }
        Ok(Contents { entries, end: decoded.valid_length as u64 })
    }

    fn length(&self) -> Result<u64, StoreError> {
        match fs::metadata(&self.path) {
            Ok(metadata) => Ok(metadata.len()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(0),
            Err(error) => Err(io_error(error)),
        }
    }
}

/// A project can come from anyone, and these paths end up in messages.
fn parse_base(text: &str) -> Result<Baseline, StoreError> {
    serde_json::from_str(text)
        .ok()
        .filter(|base: &Baseline| base.paths().all(layout::is_document_path))
        .ok_or_else(|| corrupt("it does not name the project files that it builds on"))
}

fn lost() -> StoreError {
    corrupt("it was removed or cut short while the project is open")
}

fn corrupt(reason: impl Into<String>) -> StoreError {
    StoreError::Corrupt { path: JOURNAL_FILE.to_owned(), reason: reason.into() }
}

fn too_large() -> StoreError {
    StoreError::TooLarge { path: JOURNAL_FILE.to_owned() }
}

fn io_error(source: io::Error) -> StoreError {
    StoreError::Io { path: JOURNAL_FILE.to_owned(), source }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;
    use crate::{disk::RealDisk, faulty_disk::FaultyDisk, layout::PRIVATE_FOLDER};

    fn folder() -> (TempDir, ProjectFolder) {
        let place = TempDir::new().expect("temp folder");
        let folder = ProjectFolder::open(place.path()).expect("opens");
        folder.ensure_folder(PRIVATE_FOLDER).expect("creates");
        (place, folder)
    }

    #[test]
    fn t_store_08_an_entry_that_could_not_be_confirmed_does_not_come_back() {
        for is_first in [false, true] {
            for cannot_be_taken_back in [false, true] {
                let context = format!("first: {is_first}, cannot be taken back: {cannot_be_taken_back}");
                let (_place, folder) = folder();
                let saved = Baseline::default();
                let mut journal = Journal::new(&folder);
                let mut expected = Vec::new();
                if !is_first {
                    journal.append(&RealDisk, &saved, "confirmed").expect("journals");
                    expected.push("confirmed");
                }
                let disk = FaultyDisk::new(move |call| call == 0 || cannot_be_taken_back);
                let error = journal.append(&disk, &saved, "never confirmed").expect_err("the sync fails");
                assert!(matches!(error, StoreError::Io { .. }), "{context}: {error:?}");
                assert_eq!(journal.read(Some(&saved)).expect("reads"), expected, "{context}");
                if !cannot_be_taken_back {
                    assert_eq!(Journal::new(&folder).read(Some(&saved)).expect("reads"), expected, "{context}");
                }

                journal.append(&RealDisk, &saved, "next").expect("journals again");
                expected.push("next");
                assert_eq!(journal.read(Some(&saved)).expect("reads"), expected, "{context}");
                assert_eq!(Journal::new(&folder).read(Some(&saved)).expect("reads"), expected, "{context}");
            }
        }
    }

    #[test]
    fn t_store_09_a_full_journal_takes_no_more_entries() {
        let (_place, folder) = folder();
        let mut journal = Journal::new(&folder);
        let file = fs::File::create(&journal.path).expect("creates");
        file.set_len(MAX_JOURNAL_BYTES).expect("grows");
        journal.end = Some(MAX_JOURNAL_BYTES);
        let error = journal.append(&RealDisk, &Baseline::default(), "one more").expect_err("full");
        assert!(matches!(error, StoreError::TooLarge { .. }), "{error:?}");
        assert_eq!(file.metadata().expect("exists").len(), MAX_JOURNAL_BYTES);
    }

    #[test]
    fn a_journal_that_does_not_name_the_files_it_builds_on_is_damaged() {
        let (_place, folder) = folder();
        let mut journal = Journal::new(&folder);
        let digest = serde_json::to_string(&[7; 32]).expect("encodes");
        let beginnings = [
            String::new(),
            "[]".to_owned(),
            r#"{"project.json":"no digest"}"#.to_owned(),
            format!(r#"{{"../project.json":{digest}}}"#),
            format!(r#"{{".allsmith/lock":{digest}}}"#),
        ];
        for beginning in beginnings {
            let frames = [beginning.as_str(), "entry"].map(|text| frame::encode(text).expect("short"));
            fs::write(&journal.path, frames.concat()).expect("writes");
            let error = journal.read(Some(&Baseline::default())).expect_err(&beginning);
            assert!(matches!(error, StoreError::Corrupt { .. }), "{beginning}: {error:?}");
        }
    }
}
