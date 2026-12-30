//! A sheet as DXF, in model space, with one drawing unit per millimetre of paper.

mod entities;
mod tables;

use allsmith_flat_files::dxf::{self, Frame};

use crate::page::Page;

pub fn encode(page: &Page) -> Vec<u8> {
    let frame = Frame {
        corners: [[0.0; 2], [page.width, page.height]],
        line_types: &tables::line_types(),
        layers: &tables::layers(),
        text_styles: &tables::TEXT_STYLES,
    };
    dxf::encode(&frame, |tags, space| entities::write(tags, page, space))
}
