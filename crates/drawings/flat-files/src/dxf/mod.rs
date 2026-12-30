//! What every DXF file of allsmith has around its entities.
//!
//! It is the version of AutoCAD 2000 (AC1015), which has line weights, and whose text is plain ASCII with escapes that
//! every reader understands. A length of 1 is a millimetre.

mod structure;
mod tables;
mod tags;
mod text;

pub use tables::{Frame, Layer, LineType, SOLID_LINE, TextStyle};
pub use tags::{Handle, Tags};

/// `entities` writes what is drawn. All of it belongs to the space with the handle that it is given.
pub fn encode(frame: &Frame, entities: impl FnOnce(&mut Tags, Handle)) -> Vec<u8> {
    let mut body = Tags::default();
    structure::classes(&mut body);
    let spaces = tables::write(&mut body, frame);
    structure::blocks(&mut body, &spaces);
    structure::section(&mut body, "ENTITIES");
    entities(&mut body, spaces.model);
    body.tag(0, "ENDSEC");
    structure::objects(&mut body);

    let mut file = Tags::default();
    structure::header(&mut file, frame, body.next_handle());
    file.append(body);
    file.tag(0, "EOF");
    file.into_bytes()
}
