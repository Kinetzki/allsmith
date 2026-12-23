use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

const USAGE: &str = "usage: cad-mcp --project <folder>";

/// The project folder, or what to tell the user instead.
pub fn parse(mut arguments: impl Iterator<Item = OsString>) -> Result<PathBuf, String> {
    let folder = match (arguments.next(), arguments.next(), arguments.next()) {
        (Some(option), Some(folder), None) if option == "--project" => PathBuf::from(folder),
        _ => return Err(USAGE.to_owned()),
    };
    existing(&folder)
}

/// A folder that is not there is most likely a typo, so it is never created.
fn existing(folder: &Path) -> Result<PathBuf, String> {
    if folder.is_dir() {
        return Ok(folder.to_owned());
    }
    Err(format!(
        "cad-mcp: the project folder {} does not exist. Create it first, an empty folder becomes a new project.",
        folder.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(arguments: &[&str]) -> Result<PathBuf, String> {
        parse(arguments.iter().map(OsString::from))
    }

    #[test]
    fn only_an_existing_project_folder_is_accepted() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().to_str().unwrap();
        assert_eq!(parsed(&["--project", path]), Ok(folder.path().to_owned()));
        for wrong in [&[][..], &["--project"], &[path], &["--folder", path], &["--project", path, "more"]] {
            assert_eq!(parsed(wrong), Err(USAGE.to_owned()));
        }
        let missing = folder.path().join("typo");
        assert!(parsed(&["--project", missing.to_str().unwrap()]).unwrap_err().contains("does not exist"));
        assert!(!missing.exists());
    }
}
