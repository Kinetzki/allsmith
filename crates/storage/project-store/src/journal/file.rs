use std::{
    fs, io,
    path::{Path, PathBuf},
};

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
/// Every entry repeats whole documents, so a journal outgrows the work in it.
const LARGE_JOURNAL_BYTES: u64 = 64 * 1024 * 1024;

/// The record of unsaved work, kept in the project's private folder. It starts with the digests of the saved
/// files, because its entries fit no others.
pub struct Journal {
    path: PathBuf,
    /// Where the last whole entry ends, once known.
    end: Option<u64>,
    /// Where the first entry ends, which `restart` puts all the work into.
    first_end: u64,
}

struct Contents {
    entries: Vec<String>,
    first_end: u64,
    end: u64,
}

impl Contents {
    const EMPTY: Self = Self { entries: Vec::new(), first_end: 0, end: 0 };
}

impl Journal {
    pub fn new(folder: &ProjectFolder) -> Self {
        Self { path: folder.path(JOURNAL_FILE), end: None, first_end: 0 }
    }

    /// Fails with `ExternalChange` when the entries build on other files than `saved`. Without it they are read
    /// whatever they build on, and later ones follow them.
    pub fn read(&mut self, saved: Option<&Baseline>) -> Result<Vec<String>, StoreError> {
        let Contents { entries, first_end, end } = self.contents(saved)?;
        (self.first_end, self.end) = (first_end, Some(end));
        Ok(entries)
    }

    /// Whether `restart` is worth its while. Work that is large by itself has to be repeated once for that.
    pub fn is_large(&self) -> bool {
        self.end.is_some_and(|end| end > LARGE_JOURNAL_BYTES.max(2 * self.first_end))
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
            None => {
                let contents = self.contents(Some(saved))?;
                self.first_end = contents.first_end;
                contents.end
            }
        };
        let frames = if end == 0 { beginning(saved, entry)? } else { frame::encode(entry).ok_or_else(too_large)? };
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
        if end == 0 {
            self.first_end = next_end;
        }
        Ok(())
    }

    /// Replaces all entries with this one, which has to hold all the unsaved work. A failure leaves either the old
    /// ones or this one. `scratch` names a file on the same volume.
    pub fn restart(
        &mut self,
        disk: &dyn Disk,
        scratch: &Path,
        saved: &Baseline,
        entry: &str,
    ) -> Result<(), StoreError> {
        check_size(entry.len() as u64, JOURNAL_FILE)?;
        let frames = beginning(saved, entry)?;
        if let Err(source) = disk.write_file(scratch, &frames).and_then(|()| disk.rename(scratch, &self.path)) {
            // Its space may be what the old journal needs to go on.
            if let Err(error) = disk.remove_file(scratch) {
                tracing::warn!(%error, "could not remove an unfinished journal");
            }
            return Err(io_error(source));
        }
        self.first_end = frames.len() as u64;
        self.end = Some(self.first_end);
        // Until then a power loss can bring the old entries back, which lack the latest change.
        disk.sync_file(&self.path).map_err(io_error)
    }

    pub fn clear(&mut self, disk: &dyn Disk) -> Result<(), StoreError> {
        // Emptied rather than deleted, because a deletion cannot be synced on Windows.
        if self.path.try_exists().map_err(io_error)? {
            disk.write_from(&self.path, 0, &[]).map_err(io_error)?;
        }
        (self.first_end, self.end) = (0, Some(0));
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
        let Some(beginning) = frames.next() else { return Ok(Contents::EMPTY) };
        let base = parse_base(&beginning)?;
        let entries: Vec<String> = frames.collect();
        let Some(first) = entries.first() else { return Ok(Contents::EMPTY) };
        let first_end = (frame::encoded_length(&beginning) + frame::encoded_length(first)) as u64;
        let paths = saved.map(|saved| base.differences(saved)).unwrap_or_default();
        if !paths.is_empty() {
            return Err(StoreError::ExternalChange { paths });
        }
        Ok(Contents { entries, first_end, end: decoded.valid_length as u64 })
    }

    fn length(&self) -> Result<u64, StoreError> {
        match fs::metadata(&self.path) {
            Ok(metadata) => Ok(metadata.len()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(0),
            Err(error) => Err(io_error(error)),
        }
    }
}

/// What a journal with one entry holds.
fn beginning(saved: &Baseline, entry: &str) -> Result<Vec<u8>, StoreError> {
    let base = serde_json::to_string(saved).map_err(|error| io_error(io::Error::other(error)))?;
    let mut frames = frame::encode(&base).ok_or_else(too_large)?;
    frames.extend(frame::encode(entry).ok_or_else(too_large)?);
    Ok(frames)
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
    use crate::{
        disk::RealDisk,
        faulty_disk::FaultyDisk,
        layout::{NEXT_JOURNAL_FILE, SCRATCH_FOLDER},
    };

    fn folder() -> (TempDir, ProjectFolder) {
        let place = TempDir::new().expect("temp folder");
        let folder = ProjectFolder::open(place.path()).expect("opens");
        folder.ensure_folder(SCRATCH_FOLDER).expect("creates");
        (place, folder)
    }

    fn read_again(folder: &ProjectFolder) -> Vec<String> {
        Journal::new(folder).read(Some(&Baseline::default())).expect("reads")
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
    fn t_store_12_a_restart_that_stops_anywhere_loses_nothing() {
        let saved = Baseline::default();
        let old = ["first", "second"];
        for is_killed in [false, true] {
            for call in 0.. {
                let context = format!("call {call}, killed: {is_killed}");
                let (_place, folder) = folder();
                let mut journal = Journal::new(&folder);
                for entry in old {
                    journal.append(&RealDisk, &saved, entry).expect("journals");
                }
                let disk = if is_killed { FaultyDisk::killed_at(call) } else { FaultyDisk::new(move |c| c == call) };
                let scratch = folder.path(NEXT_JOURNAL_FILE);
                let restarted = journal.restart(&disk, &scratch, &saved, "all work");

                let left = read_again(&folder);
                assert!(left == old || left == ["all work"], "{context}: {left:?}");
                if restarted.is_ok() {
                    assert_eq!(left, ["all work"], "{context}");
                    assert!(call >= 3, "written, renamed and made durable");
                }
                assert_eq!(scratch.exists(), is_killed && call < 2, "{context}: an unfinished journal is in the way");

                journal.append(&RealDisk, &saved, "next").expect("journals again");
                assert_eq!(read_again(&folder), [left, vec!["next".to_owned()]].concat(), "{context}");
                if restarted.is_ok() {
                    break;
                }
            }
        }
    }

    #[test]
    fn t_store_12_a_journal_is_large_over_64_mb_or_when_it_repeats_larger_work() {
        const MB: u64 = 1024 * 1024;
        let (_place, folder) = folder();
        let mut journal = Journal::new(&folder);
        assert!(!journal.is_large(), "nothing is known about it yet");
        let cases =
            [(1, 64 * MB, false), (1, 64 * MB + 1, true), (50 * MB, 100 * MB, false), (50 * MB, 100 * MB + 1, true)];
        for (first_end, end, expected) in cases {
            (journal.first_end, journal.end) = (first_end, Some(end));
            assert_eq!(journal.is_large(), expected, "{first_end} of {end}");
        }
    }

    #[test]
    fn t_store_12_the_size_of_the_work_is_known_again_after_reopening() {
        let (_place, folder) = folder();
        let saved = Baseline::default();
        let mut journal = Journal::new(&folder);
        journal.append(&RealDisk, &saved, "first").expect("journals");
        let first_end = journal.first_end;
        assert_eq!(Some(first_end), journal.end);
        journal.append(&RealDisk, &saved, "second").expect("journals");
        assert_eq!(journal.first_end, first_end);

        let mut read = Journal::new(&folder);
        read.read(Some(&saved)).expect("reads");
        let mut appended = Journal::new(&folder);
        appended.append(&RealDisk, &saved, "third").expect("journals");
        for reopened in [read, appended] {
            assert_eq!(reopened.first_end, first_end);
        }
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
