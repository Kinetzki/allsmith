//! Reads the brackets that KiCad writes its files in.
//!
//! The reader hands out one item after the other and keeps none of them. It counts how deep it is instead of calling
//! itself, so no file can exhaust the stack, and a list that nobody looks into is passed over without being stored.

mod list;
mod word;

use std::cell::Cell;

use crate::{KicadError, Source};
pub(crate) use list::List;
pub(crate) use word::{Word, shortened};

/// Larger files are refused (D48). Whoever opens a file can look at its size before loading it.
pub const MAX_BYTES: usize = 200_000_000;
/// KiCad's own files stay far below.
const MAX_DEPTH: usize = 100;
/// Brackets and words. A board of `MAX_BYTES` has about 30 million.
const MAX_ITEMS: usize = 50_000_000;

pub(crate) struct Reader<'a> {
    source: Source<'a>,
    at: usize,
    depth: usize,
    items: usize,
    made: usize,
    /// A place whose line is known, to count on from.
    counted: Cell<(usize, u32)>,
}

enum Token<'a> {
    Open { start: usize },
    Close,
    Word(Word<'a>),
}

impl<'a> Reader<'a> {
    pub fn new(source: Source<'a>) -> Result<Self, KicadError> {
        let reader = Self { source, at: 0, depth: 0, items: 0, made: 0, counted: Cell::new((0, 1)) };
        if source.text.len() > MAX_BYTES {
            return Err(reader.error_at(0, format!("it is larger than {} MB", MAX_BYTES / 1_000_000)));
        }
        Ok(reader)
    }

    /// The list that holds everything else, if it has one of these names.
    pub fn root(&mut self, names: &[&str]) -> Result<Option<List<'_, 'a>>, KicadError> {
        self.skip_blanks();
        if self.byte() != Some(b'(') {
            return Ok(None);
        }
        let start = self.at;
        self.token()?;
        let name = self.name();
        Ok(names.contains(&name).then_some(List { depth: self.depth, start, name, reader: self }))
    }

    fn token(&mut self) -> Result<Token<'a>, KicadError> {
        self.skip_blanks();
        let start = self.at;
        let token = match self.byte() {
            None => return Err(self.error_at(start, "it ends before its last bracket is closed")),
            Some(b'(') if self.depth == MAX_DEPTH => {
                return Err(self.error_at(start, format!("its brackets are more than {MAX_DEPTH} deep")));
            }
            Some(_) if self.items == MAX_ITEMS => {
                return Err(self.error_at(start, format!("it holds more than {MAX_ITEMS} brackets and words")));
            }
            Some(b'(') => {
                self.at += 1;
                self.depth += 1;
                Token::Open { start }
            }
            Some(b')') => {
                self.at += 1;
                self.depth -= 1;
                Token::Close
            }
            Some(b'"') => Token::Word(self.quoted()?),
            Some(_) => Token::Word(Word { raw: self.bare(), start, is_quoted: false, has_escapes: false }),
        };
        self.items += 1;
        Ok(token)
    }

    /// The first word of a list that was just opened. A text in quotes is no name and is left to be read.
    fn name(&mut self) -> &'a str {
        self.skip_blanks();
        if matches!(self.byte(), None | Some(b'(' | b')' | b'"')) { "" } else { self.bare() }
    }

    fn byte(&self) -> Option<u8> {
        self.source.text.as_bytes().get(self.at).copied()
    }

    fn bare(&mut self) -> &'a str {
        let rest = &self.source.text.as_bytes()[self.at..];
        let length = rest.iter().position(|byte| is_blank(*byte) || matches!(byte, b'(' | b')')).unwrap_or(rest.len());
        let word = &self.source.text[self.at..self.at + length];
        self.at += length;
        word
    }

    /// KiCad reads its files line by line, so a text has to end on the line it starts on.
    fn quoted(&mut self) -> Result<Word<'a>, KicadError> {
        let bytes = self.source.text.as_bytes();
        let start = self.at;
        let mut end = start + 1;
        let mut has_escapes = false;
        loop {
            match bytes.get(end) {
                Some(b'"') => break,
                None | Some(b'\n') => return Err(self.error_at(start, "a text is not closed on its line")),
                Some(b'\\') => {
                    has_escapes = true;
                    end += if matches!(bytes.get(end + 1), None | Some(b'\n')) { 1 } else { 2 };
                }
                Some(_) => end += 1,
            }
        }
        self.at = end + 1;
        Ok(Word { raw: &self.source.text[start + 1..end], start, is_quoted: true, has_escapes })
    }

    fn skip_blanks(&mut self) {
        let bytes = self.source.text.as_bytes();
        loop {
            while bytes.get(self.at).is_some_and(|byte| is_blank(*byte)) {
                self.at += 1;
            }
            if bytes.get(self.at) != Some(&b'#') || !self.is_first_on_its_line() {
                return;
            }
            let rest = &bytes[self.at..];
            self.at += rest.iter().position(|byte| *byte == b'\n').unwrap_or(rest.len());
        }
    }

    /// Only there `#` begins a comment.
    fn is_first_on_its_line(&self) -> bool {
        let before = self.source.text.as_bytes()[..self.at].iter().rev();
        before.copied().find(|byte| *byte == b'\n' || !is_blank(*byte)).is_none_or(|byte| byte == b'\n')
    }

    fn line_at(&self, at: usize) -> u32 {
        let (known, line) = self.counted.get();
        let lines = |from: usize, to: usize| {
            self.source.text.as_bytes()[from..to].iter().filter(|byte| **byte == b'\n').count() as u32
        };
        let line = if known <= at { line + lines(known, at) } else { line - lines(at, known) };
        self.counted.set((at, line));
        line
    }

    fn error_at(&self, at: usize, reason: impl Into<String>) -> KicadError {
        KicadError::Unreadable { file: self.source.file.to_owned(), line: self.line_at(at), reason: reason.into() }
    }
}

fn is_blank(byte: u8) -> bool {
    matches!(byte, b' ' | b'\n' | b'\r' | b'\t' | 0)
}
