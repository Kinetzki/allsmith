use allsmith_doc_model::{DisplayUnits, Point2, ProjectionAngle, Sheet, TitleBlock};
use allsmith_lettering::Font;
use allsmith_sheet_model::SheetFrame;

use super::{
    Anchor, Layer, Page, projection_symbol,
    text::{fit, one_line},
};

const LABEL_HEIGHT: f64 = 1.8;
const VALUE_HEIGHT: f64 = 3.5;
const TITLE_HEIGHT: f64 = 5.0;
const PADDING: f64 = 1.5;
/// Where a value stands in its cell, as a share of the cell's height. The tails of the large title need more room.
const BASELINE: f64 = 0.15;

/// As on sheets from A4 up. Smaller sheets shrink it.
struct Cell<'a> {
    at: Point2,
    size: Point2,
    label: &'a str,
    value: &'a str,
    height: f64,
}

pub fn draw(page: &mut Page, sheet: &Sheet, units: DisplayUnits, title: &TitleBlock, font: &Font) {
    let SheetFrame { shrink, border, title_block } = SheetFrame::of(sheet);
    page.rectangle(Layer::Border, border.at, border.size);
    page.rectangle(Layer::Border, title_block.at, title_block.size);
    let place = |[x, y]: Point2| [title_block.at[0] + x * shrink, title_block.at[1] + y * shrink];

    let scale = format_scale(sheet.scale);
    let projection = match sheet.projection {
        ProjectionAngle::First => "First angle",
        ProjectionAngle::Third => "Third angle",
    };
    let units = match units {
        DisplayUnits::Millimeters => "mm",
        DisplayUnits::Inches => "in",
    };
    let cell = |at, size, label, value, height| Cell { at, size, label, value, height };
    let has_tolerances = !one_line(&title.tolerances).is_empty();
    let tolerances = cell([145.0, 26.0], [35.0, 10.0], "General tolerance", &title.tolerances, VALUE_HEIGHT);
    let material_width = if has_tolerances { 45.0 } else { 80.0 };
    for cell in [
        cell([0.0, 26.0], [60.0, 10.0], "Author", &title.author, VALUE_HEIGHT),
        cell([60.0, 26.0], [40.0, 10.0], "Date", &title.date, VALUE_HEIGHT),
        cell([100.0, 26.0], [material_width, 10.0], "Material", &title.material, VALUE_HEIGHT),
        cell([0.0, 10.0], [130.0, 16.0], "Title", &title.title, TITLE_HEIGHT),
        cell([130.0, 10.0], [50.0, 16.0], "Projection", projection, LABEL_HEIGHT),
        cell([0.0, 0.0], [100.0, 10.0], "Number", &title.number, VALUE_HEIGHT),
        cell([100.0, 0.0], [30.0, 10.0], "Revision", &title.revision, VALUE_HEIGHT),
        cell([130.0, 0.0], [30.0, 10.0], "Scale", &scale, VALUE_HEIGHT),
        cell([160.0, 0.0], [20.0, 10.0], "Units", units, VALUE_HEIGHT),
    ]
    .into_iter()
    .chain(has_tolerances.then_some(tolerances))
    {
        let [x, y] = cell.at;
        let [width, height] = cell.size;
        page.rectangle(Layer::TitleBlock, place(cell.at), cell.size.map(|side| side * shrink));
        let label_at = place([x + PADDING, y + height - PADDING - LABEL_HEIGHT]);
        page.text(Layer::TitleBlock, label_at, Anchor::Left, LABEL_HEIGHT * shrink, cell.label.to_owned());
        let room = (width - 2.0 * PADDING) * shrink;
        let (value, value_height) = fit(cell.value, cell.height * shrink, room, font);
        page.text(Layer::TitleBlock, place([x + PADDING, y + height * BASELINE]), Anchor::Left, value_height, value);
    }
    projection_symbol::draw(page, place([161.0, 18.0]), shrink, sheet.projection);
}

/// Paper to model, such as 1:2 for a drawing at half size.
fn format_scale(scale: f64) -> String {
    let format = |ratio: f64| format!("{ratio:.3}").trim_end_matches('0').trim_end_matches('.').to_owned();
    if scale >= 1.0 { format!("{}:1", format(scale)) } else { format!("1:{}", format(1.0 / scale)) }
}

#[cfg(test)]
mod tests {
    use super::format_scale;

    #[test]
    fn scales_read_as_a_ratio_to_one() {
        for (scale, text) in [
            (1.0, "1:1"),
            (0.5, "1:2"),
            (0.1, "1:10"),
            (0.4, "1:2.5"),
            (1.0 / 3.0, "1:3"),
            (0.001, "1:1000"),
            (2.0, "2:1"),
            (2.5, "2.5:1"),
            (100.0, "100:1"),
        ] {
            assert_eq!(format_scale(scale), text);
        }
    }
}
