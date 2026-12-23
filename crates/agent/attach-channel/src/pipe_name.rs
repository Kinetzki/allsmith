use std::{fmt::Write, io, path::Path};

use sha2::{Digest, Sha256};

/// The same folder gives the same name however it is written: relative, through a junction, or in
/// another letter case.
pub fn for_project(folder: &Path) -> io::Result<String> {
    let canonical = folder.canonicalize()?;
    Ok(for_canonical(&canonical.to_string_lossy()))
}

fn for_canonical(path: &str) -> String {
    let mut name = String::from(r"\\.\pipe\allsmith-agent-");
    for byte in Sha256::digest(path.to_lowercase().as_bytes()) {
        // Writing to a String cannot fail.
        let _ = write!(name, "{byte:02x}");
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_is_the_hash_of_the_lower_case_path() {
        // printf 'c:\\work\\gear' | sha256sum
        let expected = r"\\.\pipe\allsmith-agent-458f538c238579d62bfaa171602f0b9296d94776120f03d80aa246985895b7fe";
        assert_eq!(for_canonical(r"C:\Work\Gear"), expected);
        assert_eq!(for_canonical(r"c:\work\gear"), expected);
        assert_ne!(for_canonical(r"c:\work\gears"), expected);
    }

    #[test]
    fn spelling_does_not_matter_but_the_folder_must_exist() {
        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("Gear");
        std::fs::create_dir(&folder).unwrap();
        let name = for_project(&folder).unwrap();
        assert_eq!(for_project(&parent.path().join("GEAR")).unwrap(), name);
        assert_eq!(for_project(&folder.join("..").join("Gear")).unwrap(), name);
        assert!(for_project(&parent.path().join("missing")).is_err());
    }
}
