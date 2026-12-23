//! The names a project folder is made of.

use crate::digest::Digest;

pub const PROJECT_FILE: &str = "project.json";
/// Each holds one JSON file per document, named by its id.
pub const DOCUMENT_FOLDERS: [&str; 3] = ["assemblies", "drawings", "parts"];
pub const IMPORTS_FOLDER: &str = "imports";

pub const PRIVATE_FOLDER: &str = ".allsmith";
pub const LOCK_FILE: &str = ".allsmith/lock";
pub const JOURNAL_FILE: &str = ".allsmith/journal";
pub const SAVE_FOLDER: &str = ".allsmith/save";
/// Unfinished exports and imports. Emptied when the project is opened.
pub const SCRATCH_FOLDER: &str = ".allsmith/tmp";

pub fn is_document_path(path: &str) -> bool {
    path == PROJECT_FILE
        || path
            .split_once('/')
            .is_some_and(|(folder, name)| DOCUMENT_FOLDERS.contains(&folder) && is_document_name(name))
}

/// Only lower case, because Windows takes two names that differ in case for one file.
pub fn is_document_name(name: &str) -> bool {
    name.strip_suffix(".json").is_some_and(|stem| {
        stem.len() == 36
            && stem.bytes().enumerate().all(|(index, byte)| match index {
                8 | 13 | 18 | 23 => byte == b'-',
                _ => is_lower_hex(byte),
            })
    })
}

pub fn import_name(digest: &Digest) -> String {
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    hex + ".step"
}

pub fn is_import_name(name: &str) -> bool {
    name.strip_suffix(".step").is_some_and(|stem| stem.len() == 64 && stem.bytes().all(is_lower_hex))
}

/// Whether a direct child of the project folder belongs to the project itself, so exports must not touch it.
pub fn is_reserved_entry(name: &str) -> bool {
    let name = name.to_uppercase();
    DOCUMENT_FOLDERS
        .into_iter()
        .chain([PROJECT_FILE, IMPORTS_FOLDER, PRIVATE_FOLDER])
        .any(|reserved| reserved.to_uppercase() == name)
}

fn is_lower_hex(byte: u8) -> bool {
    matches!(byte, b'0'..=b'9' | b'a'..=b'f')
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0f8fad5b-d9cb-469f-a165-70867728950e";

    #[test]
    fn only_the_documented_files_are_documents() {
        for path in ["project.json".to_owned(), format!("parts/{ID}.json"), format!("drawings/{ID}.json")] {
            assert!(is_document_path(&path), "{path}");
        }
        let refused = [
            String::new(),
            "other.json".to_owned(),
            "Project.json".to_owned(),
            "./project.json".to_owned(),
            "parts/bracket.json".to_owned(),
            format!("parts/{ID}"),
            format!("parts/{ID}.json.bak"),
            format!("parts/{}.json", ID.to_uppercase()),
            format!("parts/{}.json", ID.replace('-', "")),
            format!("parts\\{ID}.json"),
            format!("parts//{ID}.json"),
            format!("parts/sub/{ID}.json"),
            format!("parts/../{ID}.json"),
            format!("/parts/{ID}.json"),
            format!("imports/{ID}.json"),
            format!(".allsmith/{ID}.json"),
        ];
        for path in refused {
            assert!(!is_document_path(&path), "{path}");
        }
    }

    #[test]
    fn import_names_are_the_digest_in_hex() {
        let name = import_name(&crate::digest::of_bytes(b"abc"));
        assert_eq!(name, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad.step");
        assert!(is_import_name(&name));
        for refused in ["", ".step", "../x.step", &name.to_uppercase(), &name[1..], &format!("0{name}")] {
            assert!(!is_import_name(refused), "{refused}");
        }
    }

    #[test]
    fn reserved_entries_ignore_case() {
        for name in ["project.json", "PROJECT.JSON", "Parts", "assemblies", "drawings", "imports", ".Allsmith"] {
            assert!(is_reserved_entry(name), "{name}");
        }
        for name in ["exports", "parts2", "project.json.step"] {
            assert!(!is_reserved_entry(name), "{name}");
        }
    }
}
