//! Which versions of KiCad are read (A151).

use crate::{KicadError, reader::List};

/// The format of a file is a date. These are the last ones of KiCad 8 and 10: `SEXPR_SYMBOL_LIB_FILE_VERSION` and
/// `SEXPR_BOARD_FILE_VERSION` on the branch 8.0 and at 10.0.8.
pub(crate) struct Formats {
    pub oldest: u32,
    pub newest: u32,
}

pub(crate) const SYMBOLS: Formats = Formats { oldest: 20_231_120, newest: 20_251_024 };
pub(crate) const FOOTPRINTS: Formats = Formats { oldest: 20_240_108, newest: 20_260_206 };
/// The oldest is that of a file in one of KiCad 8's demo projects, although KiCad 8 itself writes 20231120. The newest
/// is `SEXPR_SCHEMATIC_FILE_VERSION` at 10.0.8.
pub(crate) const SCHEMATICS: Formats = Formats { oldest: 20_230_819, newest: 20_260_306 };
/// `SEXPR_BOARD_FILE_VERSION`, which footprints have as well.
pub(crate) const BOARDS: Formats = FOOTPRINTS;

/// What files written here call the program that wrote them.
pub(crate) const PROGRAM: &str = "allsmith";

/// What a file says about itself before its contents begin.
#[derive(Default)]
pub(crate) struct Header {
    format: Option<u32>,
    program: Option<String>,
    /// Whether allsmith wrote the file, and no other program since.
    pub is_ours: bool,
}

impl Header {
    /// Whether the list belongs to the header. If so, it is read.
    pub fn takes(&mut self, list: &mut List<'_, '_>) -> Result<bool, KicadError> {
        match list.name() {
            "version" => {
                let word = list.word()?;
                let format = word.raw().parse().map_err(|_| list.error_at(word, "its version is not a number"))?;
                self.format = Some(format);
            }
            "generator_version" => self.program = Some(list.text()?.into_owned()),
            "generator" => self.is_ours = list.word()?.raw() == PROGRAM,
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The format, if it is one that can be read.
    pub fn check(&self, formats: &Formats, file: &str) -> Result<u32, KicadError> {
        let found = match (self.format, &self.program) {
            (Some(format), _) if (formats.oldest..=formats.newest).contains(&format) => return Ok(format),
            (Some(format), Some(program)) => format!("{program}, format {format}"),
            (Some(format), None) if format < formats.oldest => format!("7 or older, format {format}"),
            (Some(format), None) => format!("newer than 10, format {format}"),
            (None, _) => "7 or older".to_owned(),
        };
        Err(KicadError::Version { file: file.to_owned(), found })
    }
}
