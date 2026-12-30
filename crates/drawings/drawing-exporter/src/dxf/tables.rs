use super::{
    structure::{Spaces, block_records, section},
    tags::{Handle, Tags},
};
use crate::page::{Layer, Page, Text};

const BLACK_OR_WHITE: u8 = 7;
const CONTINUOUS: &str = "Continuous";

/// Arial covers the letters of most languages but not the signs of drawings. Segoe UI Symbol is the reverse, so
/// dimensions and notes with such a sign use that one.
const TEXT_STYLE: (&str, &str) = ("Standard", "arial.ttf");
const DIMENSION_STYLE: (&str, &str) = ("Dimensions", "seguisym.ttf");
const SIGNS: [char; 4] = ['⌀', '↧', '⌴', '⌵'];

pub fn layer_name(layer: Layer) -> &'static str {
    match layer {
        Layer::Border => "BORDER",
        Layer::TitleBlock => "TITLE_BLOCK",
        Layer::Visible => "VISIBLE",
        Layer::Smooth => "SMOOTH",
        Layer::Hidden => "HIDDEN",
        Layer::Hatch => "HATCH",
        Layer::Dimensions => "DIMENSIONS",
        Layer::CuttingLines => "CUTTING_LINES",
        Layer::CuttingEnds => "CUTTING_ENDS",
        Layer::Notes => "NOTES",
    }
}

fn line_type_name(layer: Layer) -> &'static str {
    match layer {
        Layer::Hidden => "HIDDEN",
        Layer::CuttingLines => "CENTER",
        _ => CONTINUOUS,
    }
}

pub fn text_style(text: &Text) -> &'static str {
    let has_signs = text.layer == Layer::Notes && text.content.contains(SIGNS);
    if has_signs || text.layer == Layer::Dimensions { DIMENSION_STYLE.0 } else { TEXT_STYLE.0 }
}

pub fn write(tags: &mut Tags, page: &Page) -> Spaces {
    section(tags, "TABLES");
    table(tags, "VPORT", 1, |tags, table| viewport(tags, table, page));
    table(tags, "LTYPE", 5, line_types);
    table(tags, "LAYER", Layer::ALL.len() + 1, layers);
    table(tags, "STYLE", 2, text_styles);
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

/// Opens the drawing with the whole sheet in view.
fn viewport(tags: &mut Tags, table: Handle, page: &Page) {
    record(tags, "VPORT", table, "AcDbViewportTableRecord", "*Active");
    let pairs = [
        (10, [0.0, 0.0]),
        (11, [1.0, 1.0]),
        (12, [page.width / 2.0, page.height / 2.0]),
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
    tags.number(40, page.height * 1.05);
    tags.number(41, page.width / page.height);
    tags.number(42, 50.0);
}

fn line_types(tags: &mut Tags, table: Handle) {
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
    line_type(CONTINUOUS, "Solid line", &[]);
    for (layer, description) in [(Layer::Hidden, "Hidden __ __ __"), (Layer::CuttingLines, "Center ____ _ ____ _")] {
        line_type(line_type_name(layer), description, layer.pen().dashes);
    }
}

fn layers(tags: &mut Tags, table: Handle) {
    let mut layer = |name: &str, line_type: &str, hundredths_of_mm: i32| {
        record(tags, "LAYER", table, "AcDbLayerTableRecord", name);
        tags.tag(62, BLACK_OR_WHITE);
        tags.tag(6, line_type);
        tags.tag(370, hundredths_of_mm);
    };
    const DEFAULT_WEIGHT: i32 = -3;
    layer("0", CONTINUOUS, DEFAULT_WEIGHT);
    for item in Layer::ALL {
        layer(layer_name(item), line_type_name(item), (item.pen().width * 100.0).round() as i32);
    }
}

fn text_styles(tags: &mut Tags, table: Handle) {
    for (name, font_file) in [TEXT_STYLE, DIMENSION_STYLE] {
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
