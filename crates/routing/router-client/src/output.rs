//! What the router leaves behind.

use std::{
    env,
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

/// None when the file has more bytes than this.
pub fn read_limited(path: &Path, limit: u64) -> io::Result<Option<Vec<u8>>> {
    let mut content = Vec::new();
    File::open(path)?.take(limit + 1).read_to_end(&mut content)?;
    Ok((content.len() as u64 <= limit).then_some(content))
}

/// The last lines of a log, with no more bytes than this.
pub fn last_lines(path: &Path, limit: u64) -> io::Result<String> {
    let mut log = File::open(path)?;
    let start = log.metadata()?.len().saturating_sub(limit);
    log.seek(SeekFrom::Start(start))?;
    let mut end = Vec::new();
    log.take(limit).read_to_end(&mut end)?;
    let end = String::from_utf8_lossy(&end).into_owned();
    // The first line has lost its beginning, which could have been that of a path.
    Ok(if start == 0 { end } else { end.split_once('\n').map_or_else(String::new, |(_, rest)| rest.to_owned()) })
}

/// Folders that would tell who the user is, the longest first: these and the usual ones.
pub fn private_folders<'a>(folders: impl Iterator<Item = &'a Path>) -> Vec<PathBuf> {
    let known: Vec<PathBuf> = folders.map(Path::to_owned).chain([env::temp_dir()]).chain(env::home_dir()).collect();
    // Windows also knows short names such as "USERNA~1".
    let long = known.iter().filter_map(|folder| folder.canonicalize().ok());
    let long = long.map(|folder| PathBuf::from(folder.to_string_lossy().trim_start_matches(r"\\?\")));
    let mut all: Vec<PathBuf> = long.chain(known.iter().cloned()).collect();
    all.sort_by_key(|folder| std::cmp::Reverse(folder.as_os_str().len()));
    all
}

pub fn without_folders(text: &str, folders: &[PathBuf]) -> String {
    let mut text = text.to_owned();
    for folder in folders {
        let folder = folder.to_string_lossy();
        let folder = folder.trim_end_matches(['\\', '/']);
        for separator in ["\\", "/", "\\\\"] {
            text = replaced(&text, &folder.replace('\\', separator), "...");
        }
    }
    text
}

/// Windows does not care about capital letters in paths.
fn replaced(text: &str, words: &str, other: &str) -> String {
    if words.is_empty() {
        return text.to_owned();
    }
    let mut result = String::new();
    let mut rest = 0;
    for (at, _) in text.to_ascii_lowercase().match_indices(&words.to_ascii_lowercase()) {
        result.push_str(&text[rest..at]);
        result.push_str(other);
        rest = at + words.len();
    }
    result + &text[rest..]
}
