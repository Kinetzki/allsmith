use super::{
    structure::{Spaces, block_records, section},
    tags::{Handle, Tags},
};

pub const SOLID_LINE: &str = "Continuous";

/// What the entities of a file refer to, and where they are.
pub struct Frame<'a> {
    /// The lowest and the highest corner of what is drawn.
    pub corners: [[f64; 2]; 2],
    /// Besides `SOLID_LINE`.
    pub line_types: &'a [LineType<'a>],
    pub layers: &'a [Layer<'a>],
    pub text_styles: &'a [TextStyle<'a>],
}

pub struct LineType<'a> {
    pub name: &'a str,
    pub description: &'a str,
    /// The lengths of dashes and gaps in turn.
    pub dashes: &'a [f64],
}

pub struct Layer<'a> {
    pub name: &'a str,
    pub line_type: &'a str,
    /// The program that opens the file chooses it if there is none.
    pub width: Option<f64>,
}

pub struct TextStyle<'a> {
    pub name: &'a str,
    pub font_file: &'a str,
}

pub fn write(tags: &mut Tags, frame: &Frame) -> Spaces {
    section(tags, "TABLES");
    table(tags, "VPORT", 1, |tags, table| viewport(tags, table, frame));
    table(tags, "LTYPE", 3 + frame.line_types.len(), |tags, table| line_types(tags, table, frame.line_types));
    table(tags, "LAYER", 1 + frame.layers.len(), |tags, table| layers(tags, table, frame.layers));
    table(tags, "STYLE", frame.text_styles.len(), |tags, table| text_styles(tags, table, frame.text_styles));
    table(tags, "VIEW", 0, |_, _| ());
    table(tags, "UCS", 0, |_, _| ());
    table(tags, "APPID", 1, |tags, table| {
        record(tags, "APPID", table, "AcDbRegAppTableRecord", "ACAD");
    });
    table(tags, "DIMSTYLE", 1, |tags, table| {
        record(tags, "DIMSTYLE", table, "AcDbDimStyleTableRecord", "Standard");
    });
    let spaces = table(tags, "BLOCK_RECORD", 2, block_records);
    tags.tag(0, "ENDSEC");
    spaces
}

fn table<R>(tags: &mut Tags, name: &str, entries: usize, fill: impl FnOnce(&mut Tags, Handle) -> R) -> R {
    tags.tag(0, "TABLE");
    tags.tag(2, name);
    let handle = tags.table_head();
    tags.tag(70, entries);
    if name == "DIMSTYLE" {
        tags.tag(100, "AcDbDimStyleTable");
    }
    let result = fill(tags, handle);
    tags.tag(0, "ENDTAB");
    result
}

fn record(tags: &mut Tags, kind: &str, table: Handle, class: &str, name: &str) {
    tags.object(kind, table, &["AcDbSymbolTableRecord", class]);
    tags.tag(2, name);
    tags.tag(70, 0);
}

/// Opens the file with everything in view.
fn viewport(tags: &mut Tags, table: Handle, frame: &Frame) {
    let [low, high] = frame.corners;
    let [width, height] = [0, 1].map(|axis| high[axis] - low[axis]);
    record(tags, "VPORT", table, "AcDbViewportTableRecord", "*Active");
    let pairs = [
        (10, [0.0, 0.0]),
        (11, [1.0, 1.0]),
        (12, [low[0] + width / 2.0, low[1] + height / 2.0]),
        (13, [0.0, 0.0]),
        (14, [10.0, 10.0]),
        (15, [10.0, 10.0]),
    ];
    for (code, [x, y]) in pairs {
        tags.number(code, x);
        tags.number(code + 10, y);
    }
    for (code, value) in [(16, 0.0), (26, 0.0), (36, 1.0), (17, 0.0), (27, 0.0), (37, 0.0)] {
        tags.number(code, value);
    }
    tags.number(40, height * 1.05);
    tags.number(41, width / height);
    tags.number(42, 50.0);
}

fn line_types(tags: &mut Tags, table: Handle, own: &[LineType]) {
    let mut line_type = |name: &str, description: &str, dashes: &[f64]| {
        record(tags, "LTYPE", table, "AcDbLinetypeTableRecord", name);
        tags.tag(3, description);
        tags.tag(72, 65);
        tags.tag(73, dashes.len());
        tags.number(40, dashes.iter().sum());
        for (index, length) in dashes.iter().enumerate() {
            let is_space = index % 2 == 1;
            tags.number(49, if is_space { -length } else { *length });
            tags.tag(74, 0);
        }
    };
    line_type("ByBlock", "", &[]);
    line_type("ByLayer", "", &[]);
    line_type(SOLID_LINE, "Solid line", &[]);
    own.iter().for_each(|own| line_type(own.name, own.description, own.dashes));
}

fn layers(tags: &mut Tags, table: Handle, own: &[Layer]) {
    const BLACK_OR_WHITE: u8 = 7;
    const LEFT_TO_THE_PROGRAM: i32 = -3;
    let zero = Layer { name: "0", line_type: SOLID_LINE, width: None };
    for Layer { name, line_type, width } in std::iter::once(&zero).chain(own) {
        record(tags, "LAYER", table, "AcDbLayerTableRecord", name);
        tags.tag(62, BLACK_OR_WHITE);
        tags.tag(6, line_type);
        let hundredths = width.map_or(LEFT_TO_THE_PROGRAM, |width| (width * 100.0).round() as i32);
        tags.tag(370, hundredths);
    }
}

fn text_styles(tags: &mut Tags, table: Handle, own: &[TextStyle]) {
    for TextStyle { name, font_file } in own {
        record(tags, "STYLE", table, "AcDbTextStyleTableRecord", name);
        tags.number(40, 0.0);
        tags.number(41, 1.0);
        tags.number(50, 0.0);
        tags.tag(71, 0);
        tags.number(42, 3.5);
        tags.tag(3, font_file);
        tags.tag(4, "");
    }
}
