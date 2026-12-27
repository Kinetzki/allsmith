use std::{collections::BTreeMap, str::Utf8Error};

use super::ProjectError;
use crate::{
    KicadError, LeftOut, Reading, Source,
    schematic::{SheetFile, beside},
    settings::TopSheet,
};

pub type Read<'a, E> = &'a dyn Fn(&str) -> Result<Option<Vec<u8>>, E>;
/// By their paths, seen from the folder of the project.
type SheetFiles = BTreeMap<String, SheetFile>;

pub struct Loader<'a, E> {
    read: Read<'a, E>,
    pub left_out: Vec<LeftOut>,
}

impl<'a, E> Loader<'a, E> {
    pub fn new(read: Read<'a, E>) -> Self {
        Self { read, left_out: Vec::new() }
    }

    pub fn keep<T>(&mut self, reading: Reading<T>) -> T {
        self.left_out.extend(reading.left_out);
        reading.item
    }

    /// `None` when there is no such file.
    pub fn file<T>(
        &mut self,
        path: &str,
        parse: impl FnOnce(Source<'_>) -> Result<Reading<T>, KicadError>,
    ) -> Result<Option<T>, ProjectError<E>> {
        let Some(bytes) = (self.read)(path).map_err(ProjectError::Files)? else { return Ok(None) };
        let text = str::from_utf8(&bytes).map_err(|error| not_text(path, &bytes, error))?;
        let reading = parse(Source { file: path, text })?;
        Ok(Some(self.keep(reading)))
    }

    /// The same for a file without which the project can be opened as well. When it cannot be read, `what` is lost.
    pub fn extra<T>(
        &mut self,
        path: &str,
        what: &str,
        parse: impl FnOnce(Source<'_>) -> Result<Reading<T>, KicadError>,
    ) -> Result<Option<T>, ProjectError<E>> {
        match self.file(path, parse) {
            Err(ProjectError::Kicad(KicadError::Unreadable { file, line, reason })) => {
                self.left_out.push(LeftOut { file, what: format!("{what}: {reason}"), count: 1, line });
                Ok(None)
            }
            read => read,
        }
    }

    /// The top-level sheets of the project `name`, and the files of all its sheets. Where the settings name none that
    /// exist, as in a project that was made from another one, KiCad takes the file with the name of the project.
    pub fn top_sheets(
        &mut self,
        name: &str,
        named: &[TopSheet],
    ) -> Result<(Vec<TopSheet>, SheetFiles), ProjectError<E>> {
        let files = self.sheets(named)?;
        if !files.is_empty() {
            let called = |top: &TopSheet| if top.name.trim().is_empty() { name.to_owned() } else { top.name.clone() };
            let tops = named.iter().map(|top| TopSheet { name: called(top), file: top.file.clone() });
            return Ok((tops.collect(), files));
        }
        let only = vec![TopSheet { name: name.to_owned(), file: format!("{name}.kicad_sch") }];
        let files = self.sheets(&only)?;
        Ok((only, files))
    }

    /// The files of these sheets and of all sheets in them, each read once however often it is used. One that is
    /// missing is listed at the file that names it.
    fn sheets(&mut self, tops: &[TopSheet]) -> Result<SheetFiles, ProjectError<E>> {
        let mut files = SheetFiles::new();
        let mut waiting: Vec<(String, Option<LeftOut>)> = tops.iter().map(|top| (top.file.clone(), None)).collect();
        while let Some((path, named_by)) = waiting.pop() {
            if files.contains_key(&path) {
                continue;
            }
            let Some(file) = self.file(&path, SheetFile::read)? else {
                self.left_out.extend(named_by);
                continue;
            };
            for link in file.sheets() {
                let what = format!("the sheet {}, whose file is missing", link.file);
                let missing = LeftOut { file: path.clone(), what, count: 1, line: link.line };
                waiting.push((beside(&path, &link.file), Some(missing)));
            }
            files.insert(path, file);
        }
        Ok(files)
    }
}

fn not_text(file: &str, bytes: &[u8], error: Utf8Error) -> KicadError {
    let before = &bytes[..error.valid_up_to()];
    let line = 1 + before.iter().filter(|byte| **byte == b'\n').count() as u32;
    KicadError::Unreadable { file: file.to_owned(), line, reason: "it is not text in UTF-8".to_owned() }
}
