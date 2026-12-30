//! DXF files from other programs, as lines, arcs and circles for a sketch (A768 to A770).

mod blocks;
mod document;
mod drawn;
mod joining;
mod kind;
mod placed;
mod round;
mod shape;
mod spline;
mod tags;
mod unit;

use thiserror::Error;

pub use kind::{Kind, LeftOut};
pub use unit::Unit;

use crate::{Curve, Point, curve::corners};
use blocks::Walk;
use document::Document;
use drawn::Drawn;
use placed::Placed;

pub const MAX_FILE_BYTES: usize = 20 * 1024 * 1024;
pub const MAX_CURVES: usize = 4_000;

#[derive(Debug, Clone, PartialEq)]
pub struct FlatFile {
    /// In millimetres, in the order of the file.
    pub curves: Vec<Curve>,
    /// The lowest and the highest corner of what is drawn.
    pub corners: [Point; 2],
    /// What a length of 1 in the file means.
    pub unit: Unit,
    /// Whether the file says so itself.
    pub names_unit: bool,
    /// How many ends had a small gap that is closed now.
    pub joined: usize,
    pub left_out: Vec<LeftOut>,
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum NotRead {
    #[error("this file cannot be read as DXF: {reason}")]
    NotDxf { reason: String },
    #[error("the file has more than {} MB", MAX_FILE_BYTES / (1024 * 1024))]
    TooLarge,
    #[error("{}", too_many(*count))]
    TooManyCurves { count: usize },
    #[error("the file has no lines, arcs, circles, ellipses or splines")]
    Nothing { left_out: Vec<LeftOut> },
}

impl NotRead {
    fn not_dxf(reason: impl Into<String>) -> Self {
        Self::NotDxf { reason: reason.into() }
    }
}

fn too_many(count: usize) -> String {
    let count = if count > Drawn::MOST { format!("more than {}", Drawn::MOST) } else { count.to_string() };
    format!("the file has {count} curves, but only {MAX_CURVES} can be taken")
}

/// Reads what is drawn in the model of the file. `unit` counts more than the unit that the file names.
pub fn read(bytes: &[u8], unit: Option<Unit>) -> Result<FlatFile, NotRead> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(NotRead::TooLarge);
    }
    known_by_its_beginning(bytes)?;
    let document = Document::read(bytes)?;
    let unit_used = unit.or(document.unit).unwrap_or(Unit::Millimetre);
    let (drawn, left_out) = Walk::through(&document, &Placed::scaled([unit_used.millimetres(); 2]))?;
    let (curves, joined) = joining::join(&drawn);
    if curves.len() > MAX_CURVES {
        return Err(NotRead::TooManyCurves { count: curves.len() });
    }
    let Some(corners) = corners(&curves) else {
        return Err(NotRead::Nothing { left_out });
    };
    Ok(FlatFile { curves, corners, unit: unit_used, names_unit: document.unit.is_some(), joined, left_out })
}

/// Says what to do about files that others often send instead.
fn known_by_its_beginning(bytes: &[u8]) -> Result<(), NotRead> {
    let known: [(&[u8], &str); 5] = [
        (b"AutoCAD Binary DXF", "it is a binary DXF file. Save it again as an ASCII or text DXF file"),
        (b"AC10", "it is a DWG file. Save it again as DXF"),
        (b"%PDF", "it is a PDF file"),
        (b"<", "it is an SVG, XML or HTML file"),
        (b"PK\x03\x04", "it is a ZIP file. Unpack it first"),
    ];
    match known.iter().find(|(beginning, _)| bytes.starts_with(beginning)) {
        Some((_, reason)) => Err(NotRead::not_dxf(*reason)),
        None => Ok(()),
    }
}
