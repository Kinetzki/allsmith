use super::tags::{Handle, Tags};
use crate::page::Page;

/// The block records of the drawing itself and of its unused print layout.
pub struct Spaces {
    pub model: Handle,
    pub paper: Handle,
}

const MODEL_SPACE: &str = "*Model_Space";
const PAPER_SPACE: &str = "*Paper_Space";
const MILLIMETRES: u8 = 4;

pub fn header(tags: &mut Tags, page: &Page, next_handle: Handle) {
    section(tags, "HEADER");
    let corner = [page.width, page.height];
    tags.tag(9, "$ACADVER");
    tags.tag(1, "AC1015");
    tags.tag(9, "$DWGCODEPAGE");
    tags.tag(3, "ANSI_1252");
    tags.tag(9, "$HANDSEED");
    tags.tag(5, next_handle);
    tags.tag(9, "$INSUNITS");
    tags.tag(70, MILLIMETRES);
    tags.tag(9, "$MEASUREMENT");
    tags.tag(70, 1);
    tags.tag(9, "$LWDISPLAY");
    tags.tag(290, 1);
    tags.tag(9, "$LTSCALE");
    tags.number(40, 1.0);
    for (name, corner) in [("$EXTMIN", [0.0; 2]), ("$EXTMAX", corner)] {
        tags.tag(9, name);
        tags.point(10, corner);
    }
    for (name, [x, y]) in [("$LIMMIN", [0.0; 2]), ("$LIMMAX", corner)] {
        tags.tag(9, name);
        tags.number(10, x);
        tags.number(20, y);
    }
    tags.tag(0, "ENDSEC");
}

pub fn classes(tags: &mut Tags) {
    section(tags, "CLASSES");
    tags.tag(0, "ENDSEC");
}

/// The table entries that `blocks` completes.
pub fn block_records(tags: &mut Tags, table: Handle) -> Spaces {
    let mut record = |name| {
        let handle = tags.object("BLOCK_RECORD", table, &["AcDbSymbolTableRecord", "AcDbBlockTableRecord"]);
        tags.tag(2, name);
        handle
    };
    Spaces { model: record(MODEL_SPACE), paper: record(PAPER_SPACE) }
}

pub fn blocks(tags: &mut Tags, spaces: &Spaces) {
    section(tags, "BLOCKS");
    for (name, record) in [(MODEL_SPACE, spaces.model), (PAPER_SPACE, spaces.paper)] {
        tags.object("BLOCK", record, &["AcDbEntity"]);
        tags.tag(8, 0);
        tags.tag(100, "AcDbBlockBegin");
        tags.tag(2, name);
        tags.tag(70, 0);
        tags.point(10, [0.0; 2]);
        tags.tag(3, name);
        tags.tag(1, "");
        tags.object("ENDBLK", record, &["AcDbEntity"]);
        tags.tag(8, 0);
        tags.tag(100, "AcDbBlockEnd");
    }
    tags.tag(0, "ENDSEC");
}

pub fn objects(tags: &mut Tags) {
    section(tags, "OBJECTS");
    let root = tags.object("DICTIONARY", Handle::NONE, &["AcDbDictionary"]);
    tags.tag(281, 1);
    tags.tag(3, "ACAD_GROUP");
    tags.tag(350, tags.next_handle());
    tags.object("DICTIONARY", root, &["AcDbDictionary"]);
    tags.tag(281, 1);
    tags.tag(0, "ENDSEC");
}

pub fn section(tags: &mut Tags, name: &str) {
    tags.tag(0, "SECTION");
    tags.tag(2, name);
}
