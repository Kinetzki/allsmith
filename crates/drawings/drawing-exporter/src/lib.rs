//! Encodes a sheet as PDF or DXF, and draws it for pictures.
//!
//! `page` decides what is drawn where. The encoders below it only translate its primitives, so
//! all of them always show the same drawing.

mod dxf;
mod page;
mod pdf;
mod scene;

use allsmith_flat_scene::FlatScene;
use allsmith_lettering::{Damaged, Font};
use allsmith_sheet_model::RenderedSheet;
use thiserror::Error;

use page::Page;

#[derive(Debug, Error)]
pub enum EncodeError {
    #[error("a PDF page can be at most {limit} mm wide and high; use a smaller sheet or export DXF")]
    PageTooLarge { limit: f64 },
    #[error("the sheet could not be encoded: {0}")]
    Failed(String),
}

impl From<Damaged> for EncodeError {
    fn from(error: Damaged) -> Self {
        Self::Failed(error.to_string())
    }
}

/// One page of the sheet's size, at 1:1.
pub fn to_pdf(sheet: &RenderedSheet) -> Result<Vec<u8>, EncodeError> {
    let font = Font::embedded()?;
    pdf::encode(&Page::lay_out(sheet, &font)?, &font)
}

/// What the PDF shows, ready to draw.
pub fn to_scene(sheet: &RenderedSheet) -> Result<FlatScene, EncodeError> {
    let font = Font::embedded()?;
    Ok(scene::draw(&Page::lay_out(sheet, &font)?, &font))
}

/// AutoCAD 2000 format in millimetres of paper, readable by every common CAD program.
pub fn to_dxf(sheet: &RenderedSheet) -> Result<Vec<u8>, EncodeError> {
    let font = Font::embedded()?;
    Ok(dxf::encode(&Page::lay_out(sheet, &font)?))
}
