//! AutoCAD 2000 (AC1015) DXF. That version has line weights, and its text is plain ASCII with
//! escapes that every reader understands.

mod entities;
mod structure;
mod tables;
mod tags;
mod text;

use crate::page::Page;
use tags::Tags;

pub fn encode(page: &Page) -> Vec<u8> {
    let mut body = Tags::default();
    structure::classes(&mut body);
    let spaces = tables::write(&mut body, page);
    structure::blocks(&mut body, &spaces);
    entities::write(&mut body, page, spaces.model);
    structure::objects(&mut body);

    let mut file = Tags::default();
    structure::header(&mut file, page, body.next_handle());
    file.append(body);
    file.tag(0, "EOF");
    file.into_bytes()
}
