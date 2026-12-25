use std::borrow::Cow;

use super::{Reader, Token, Word, shortened};
use crate::KicadError;

/// Corners of curves, pins of stacked numbers and strokes of letters: what a few words can make very many of.
const MAX_MADE: usize = 5_000_000;
/// More than the font has for any letter, counted by the bytes that letters take up.
const STROKES_PER_BYTE: usize = 20;

/// `(name ...)`, read item by item.
pub(crate) struct List<'r, 'a> {
    pub(super) reader: &'r mut Reader<'a>,
    /// How deep the reader is within this list.
    pub(super) depth: usize,
    pub(super) start: usize,
    pub(super) name: &'a str,
}

impl<'a> List<'_, 'a> {
    /// The word right after the bracket. Empty when a text or another list stands there.
    pub fn name(&self) -> &'a str {
        self.name
    }

    pub fn file(&self) -> &'a str {
        self.reader.source.file
    }

    pub fn line(&self) -> u32 {
        self.reader.line_at(self.start)
    }

    pub fn error(&self, reason: impl Into<String>) -> KicadError {
        self.reader.error_at(self.start, reason)
    }

    pub fn error_at(&self, word: Word<'_>, reason: impl Into<String>) -> KicadError {
        self.reader.error_at(word.start, reason)
    }

    pub fn at_most(&self, limit: usize, count: usize, what: &str) -> Result<(), KicadError> {
        if count <= limit { Ok(()) } else { Err(self.error(format!("it has more than {limit} {what}"))) }
    }

    /// Counts what is made of this list, to be called before it takes up memory.
    pub fn makes(&mut self, count: usize) -> Result<(), KicadError> {
        self.reader.made = self.reader.made.saturating_add(count);
        if self.reader.made > MAX_MADE {
            return Err(self.error(format!("its curves, letters and pins come to more than {MAX_MADE} pieces")));
        }
        Ok(())
    }

    /// Counts the strokes of a text, to be called before it is measured or drawn.
    pub fn draws(&mut self, text: &str) -> Result<(), KicadError> {
        self.makes(text.len().saturating_mul(STROKES_PER_BYTE))
    }

    /// The next list in this one. What was not read of the one before is passed over.
    ///
    /// A word alone counts as a list that holds nothing: KiCad 8 writes `hide` where KiCad 10 writes `(hide yes)`.
    pub fn next_list(&mut self) -> Result<Option<List<'_, 'a>>, KicadError> {
        if !self.is_open()? {
            return Ok(None);
        }
        let (start, name) = match self.reader.token()? {
            Token::Close => return Ok(None),
            Token::Open { start } => (start, self.reader.name()),
            Token::Word(word) => (word.start, word.raw),
        };
        Ok(Some(List { depth: self.depth + 1, start, name, reader: self.reader }))
    }

    /// The next word, unless a list or the end comes first.
    pub fn next_word(&mut self) -> Result<Option<Word<'a>>, KicadError> {
        if !self.is_open()? {
            return Ok(None);
        }
        self.reader.skip_blanks();
        if matches!(self.reader.byte(), Some(b'(' | b')')) {
            return Ok(None);
        }
        match self.reader.token()? {
            Token::Word(word) => Ok(Some(word)),
            Token::Open { .. } | Token::Close => Ok(None),
        }
    }

    /// Passes over what was not read of the list before, and says whether this one goes on.
    fn is_open(&mut self) -> Result<bool, KicadError> {
        self.skip_to(self.depth)?;
        Ok(self.reader.depth == self.depth)
    }

    fn skip_to(&mut self, depth: usize) -> Result<(), KicadError> {
        while self.reader.depth > depth {
            self.reader.token()?;
        }
        Ok(())
    }

    /// To be asked of the root once it was read to its end. With one bracket too many, a file would lose everything after
    /// it without a word.
    pub fn check_end(&mut self) -> Result<(), KicadError> {
        self.reader.skip_blanks();
        match self.reader.byte() {
            Some(_) => Err(self.reader.error_at(self.reader.at, "it goes on after its last bracket is closed")),
            None => Ok(()),
        }
    }

    /// As it stands in the file, up to where it was read.
    pub fn text_so_far(&self) -> &'a str {
        &self.reader.source.text[self.start..self.reader.at]
    }

    /// The list with no more blanks than it needs and without the lists of these names. To be called before anything
    /// of it was read.
    pub fn copied(&mut self, without: &[&str]) -> Result<String, KicadError> {
        let mut text = format!("({}", self.name);
        while self.reader.depth >= self.depth {
            match self.reader.token()? {
                Token::Close => text.push(')'),
                Token::Open { .. } => {
                    let name = self.reader.name();
                    if without.contains(&name) {
                        self.skip_to(self.reader.depth - 1)?;
                    } else {
                        text.extend(["(", name]);
                    }
                }
                Token::Word(word) => {
                    if !text.ends_with('(') {
                        text.push(' ');
                    }
                    let quote = if word.is_quoted { "\"" } else { "" };
                    text.extend([quote, word.raw, quote]);
                }
            }
        }
        Ok(text)
    }

    pub fn word(&mut self) -> Result<Word<'a>, KicadError> {
        self.next_word()?.ok_or_else(|| self.error(format!("something is missing in `{}`", shortened(self.name))))
    }

    /// The next word as a person reads it.
    pub fn text(&mut self) -> Result<Cow<'a, str>, KicadError> {
        Ok(self.word()?.text())
    }

    pub fn number(&mut self) -> Result<f64, KicadError> {
        let word = self.word()?;
        self.as_number(word)
    }

    pub fn next_number(&mut self) -> Result<Option<f64>, KicadError> {
        self.next_word()?.map(|word| self.as_number(word)).transpose()
    }

    pub fn as_number(&self, word: Word<'_>) -> Result<f64, KicadError> {
        let number = word.raw.parse().ok().filter(|number: &f64| number.is_finite());
        number.ok_or_else(|| self.error_at(word, format!("`{}` is not a number", shortened(word.raw))))
    }

    /// Whether a mark is set. One without `yes` or `no` is.
    pub fn yes(&mut self) -> Result<bool, KicadError> {
        let Some(word) = self.next_word()? else { return Ok(true) };
        match word.raw {
            "yes" | "true" => Ok(true),
            "no" | "false" => Ok(false),
            _ => Err(self.error_at(word, format!("`{}` is neither yes nor no", shortened(word.raw)))),
        }
    }
}
