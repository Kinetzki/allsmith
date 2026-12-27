use std::{fs::File, io::Read, path::Path};

use crate::StoreError;

/// The largest project file or STEP file that is read or stored.
pub const MAX_FILE_BYTES: u64 = 200 * 1024 * 1024;
/// The most that the files of a project take up together, because all of them are kept in memory.
pub const MAX_TOTAL_BYTES: u64 = 1024 * 1024 * 1024;

/// `label` names the file in errors.
pub fn read_limited(path: &Path, label: &str) -> Result<Vec<u8>, StoreError> {
    read_at_most(path, label, MAX_FILE_BYTES)
}

pub fn read_at_most(path: &Path, label: &str, limit: u64) -> Result<Vec<u8>, StoreError> {
    let io_error = |source| StoreError::Io { path: label.to_owned(), source };
    let file = File::open(path).map_err(io_error)?;
    let length = file.metadata().map_err(io_error)?.len();
    check_limit(length, label, limit)?;
    let mut bytes = Vec::with_capacity(usize::try_from(length).unwrap_or_default());
    // The file can grow after its size was checked.
    file.take(limit + 1).read_to_end(&mut bytes).map_err(io_error)?;
    check_limit(bytes.len() as u64, label, limit)?;
    Ok(bytes)
}

pub fn check_size(length: u64, label: &str) -> Result<(), StoreError> {
    check_limit(length, label, MAX_FILE_BYTES)
}

fn check_limit(length: u64, label: &str, limit: u64) -> Result<(), StoreError> {
    if length > limit { Err(StoreError::TooLarge { path: label.to_owned() }) } else { Ok(()) }
}

/// Checks every document and all of them together.
pub fn check_sizes<'a>(documents: impl Iterator<Item = (&'a str, u64)>) -> Result<(), StoreError> {
    let mut total = 0;
    for (path, length) in documents {
        check_size(length, path)?;
        total += length;
    }
    if total > MAX_TOTAL_BYTES { Err(StoreError::TooLarge { path: "the project".to_owned() }) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t_store_09_documents_are_limited_one_by_one_and_together() {
        let refused = |lengths: &[u64]| match check_sizes(lengths.iter().map(|length| ("a.json", *length))) {
            Ok(()) => None,
            Err(StoreError::TooLarge { path }) => Some(path),
            Err(error) => panic!("{error:?}"),
        };
        let mut lengths = vec![MAX_FILE_BYTES; 5];
        lengths.push(MAX_TOTAL_BYTES - 5 * MAX_FILE_BYTES);
        assert_eq!(refused(&lengths), None);
        lengths.push(1);
        assert_eq!(refused(&lengths).as_deref(), Some("the project"));
        assert_eq!(refused(&[MAX_FILE_BYTES + 1]).as_deref(), Some("a.json"));
        assert_eq!(refused(&[u64::MAX, u64::MAX]).as_deref(), Some("a.json"));
    }
}
