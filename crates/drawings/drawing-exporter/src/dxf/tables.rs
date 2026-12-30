use allsmith_flat_files::dxf::{self, LineType, SOLID_LINE, TextStyle};

use crate::page::{Layer, Text};

const TEXT_STYLE: &str = "Standard";
const DIMENSION_STYLE: &str = "Dimensions";
const SIGNS: [char; 4] = ['⌀', '↧', '⌴', '⌵'];

/// Arial covers the letters of most languages but not the signs of drawings. Segoe UI Symbol is the reverse, so
/// dimensions and notes with such a sign use that one.
pub const TEXT_STYLES: [TextStyle; 2] = [
    TextStyle { name: TEXT_STYLE, font_file: "arial.ttf" },
    TextStyle { name: DIMENSION_STYLE, font_file: "seguisym.ttf" },
];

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
        _ => SOLID_LINE,
    }
}

pub fn text_style(text: &Text) -> &'static str {
    let has_signs = text.layer == Layer::Notes && text.content.contains(SIGNS);
    if has_signs || text.layer == Layer::Dimensions { DIMENSION_STYLE } else { TEXT_STYLE }
}

pub fn line_types() -> [LineType<'static>; 2] {
    [(Layer::Hidden, "Hidden __ __ __"), (Layer::CuttingLines, "Center ____ _ ____ _")]
        .map(|(layer, description)| LineType { name: line_type_name(layer), description, dashes: layer.pen().dashes })
}

pub fn layers() -> [dxf::Layer<'static>; Layer::ALL.len()] {
    Layer::ALL.map(|layer| dxf::Layer {
        name: layer_name(layer),
        line_type: line_type_name(layer),
        width: Some(layer.pen().width),
    })
}
