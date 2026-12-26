//! Files in the app's config folder.

use std::{fs, io, path::Path};

/// Whoever reads the file meanwhile finds either the old or the new contents, never a part of them.
pub fn replace(path: &Path, contents: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".new");
    fs::write(&temporary, contents)?;
    fs::rename(&temporary, path)
}
