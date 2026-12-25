use std::{collections::BTreeMap, io::Cursor, io::Read};

use zip::ZipArchive;

use crate::picture::Picture;

/// The files in a package by name, unpacked with the crate `zip`.
pub struct Package {
    pub names: Vec<String>,
    texts: BTreeMap<String, String>,
}

impl Package {
    pub fn open(bytes: &[u8]) -> Self {
        let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut package = Self { names: Vec::new(), texts: BTreeMap::new() };
        for index in 0..archive.len() {
            let mut file = archive.by_index(index).unwrap();
            let name = file.name().unwrap().into_owned();
            let mut text = String::new();
            // Fails when the size or the checksum is wrong.
            file.read_to_string(&mut text).unwrap();
            package.names.push(name.clone());
            package.texts.insert(name, text);
        }
        package
    }

    /// `name` is what comes after the board's name.
    pub fn text(&self, name: &str) -> &str {
        let found = self.texts.iter().find(|(file, _)| file.ends_with(&format!("-{name}")));
        found.unwrap_or_else(|| panic!("{name} is not among {:?}", self.names)).1
    }

    pub fn layer(&self, name: &str) -> Picture {
        Picture::read(self.text(&format!("{name}.gbr")))
    }

    /// A drill file without its comments, which are those from the first semicolon on.
    pub fn drilled(&self, name: &str) -> Vec<&str> {
        self.text(&format!("{name}.drl")).lines().filter(|line| !line.starts_with(';')).collect()
    }

    pub fn rows(&self, name: &str) -> Vec<&str> {
        self.text(&format!("{name}.csv")).split_terminator("\r\n").collect()
    }
}
