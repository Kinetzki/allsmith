//! The text of a document's file: JSON with one line for each item, so that a diff shows what changed.

use std::io::{self, Write};

use allsmith_doc_checks::{Check, DocError};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::ser::Formatter;

use crate::{Board, Circuit, Footprint, SimulationModel, Symbol, check};

pub trait DocumentFile: Serialize + DeserializeOwned {
    /// How deep lines are broken. Below that, everything stays on the line of its item.
    const DEPTH: usize;
    fn check(&self) -> Check;
}

macro_rules! document_files {
    ($($document:ty, $depth:literal, $check:path;)+) => {$(
        impl DocumentFile for $document {
            const DEPTH: usize = $depth;
            fn check(&self) -> Check {
                $check(self)
            }
        }
    )+};
}

document_files! {
    Circuit, 4, check::circuit;
    Board, 2, check::board;
    Symbol, 4, check::symbol;
    Footprint, 2, check::footprint;
    SimulationModel, 3, check::simulation_model;
}

pub fn write<T: DocumentFile>(document: &T) -> String {
    let mut text = Vec::new();
    let lines = Lines { depth: 0, broken: T::DEPTH, is_empty: true };
    let mut serializer = serde_json::Serializer::with_formatter(&mut text, lines);
    document.serialize(&mut serializer).expect("documents have string keys, and memory can be written");
    text.push(b'\n');
    String::from_utf8(text).expect("JSON is text")
}

/// `file` is named in the error.
pub fn read<T: DocumentFile>(file: &str, text: &str) -> Result<T, DocError> {
    let corrupt = |reason: String| DocError::CorruptFile { file: file.to_owned(), reason };
    let document: T = serde_json::from_str(text).map_err(|error| corrupt(error.to_string()))?;
    match document.check() {
        Ok(()) => Ok(document),
        Err(error) => Err(corrupt(error.to_string())),
    }
}

struct Lines {
    depth: usize,
    broken: usize,
    is_empty: bool,
}

impl Lines {
    fn open<W: ?Sized + Write>(&mut self, writer: &mut W, bracket: &[u8]) -> io::Result<()> {
        self.depth += 1;
        self.is_empty = true;
        writer.write_all(bracket)
    }

    fn close<W: ?Sized + Write>(&mut self, writer: &mut W, bracket: &[u8]) -> io::Result<()> {
        self.depth -= 1;
        if !self.is_empty && self.depth < self.broken {
            self.new_line(writer)?;
        }
        self.is_empty = false;
        writer.write_all(bracket)
    }

    fn item<W: ?Sized + Write>(&mut self, writer: &mut W, first: bool) -> io::Result<()> {
        self.is_empty = false;
        match (first, self.depth <= self.broken) {
            (true, true) => self.new_line(writer),
            (false, true) => {
                writer.write_all(b",")?;
                self.new_line(writer)
            }
            (true, false) => Ok(()),
            (false, false) => writer.write_all(b", "),
        }
    }

    fn new_line<W: ?Sized + Write>(&self, writer: &mut W) -> io::Result<()> {
        writer.write_all(b"\n")?;
        (0..self.depth).try_for_each(|_| writer.write_all(b"  "))
    }
}

impl Formatter for Lines {
    fn begin_array<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.open(writer, b"[")
    }

    fn end_array<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.close(writer, b"]")
    }

    fn begin_array_value<W: ?Sized + Write>(&mut self, writer: &mut W, first: bool) -> io::Result<()> {
        self.item(writer, first)
    }

    fn begin_object<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.open(writer, b"{")
    }

    fn end_object<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.close(writer, b"}")
    }

    fn begin_object_key<W: ?Sized + Write>(&mut self, writer: &mut W, first: bool) -> io::Result<()> {
        self.item(writer, first)
    }

    fn begin_object_value<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        writer.write_all(b": ")
    }
}
