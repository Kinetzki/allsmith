//! The file that the shipped library lies in.
//!
//! It begins with a mark, the version of this format, and the sizes of the index before and after it is unpacked. The
//! index follows, then blocks with the texts of KiCad, all of them compressed. So one part costs no more than the few
//! blocks that hold it and what it is derived from.

mod compressed;
mod index;
mod reading;
mod writing;

pub(crate) use index::{Index, Item, Library, ModelFile, Outline, Place};
pub(crate) use reading::{Damage, Packed};
pub(crate) use writing::{NewItem, NewLibrary, NewModelFile, write};

/// With an end of line, so that a program that takes the file for a text gives itself away.
const MARK: [u8; 16] = *b"allsmith parts\r\n";
/// To be counted up with every change to what follows it.
const FORMAT: u32 = 3;
