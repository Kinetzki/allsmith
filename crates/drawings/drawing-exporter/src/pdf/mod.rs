//! A single-page PDF. The page content is written in millimetres and scaled to points once.

mod content;
mod font;

use allsmith_lettering::Font;
use miniz_oxide::deflate::compress_to_vec_zlib;
use pdf_writer::{Filter, Finish, Name, Pdf, Rect, Ref, TextStr};

use crate::{
    EncodeError,
    page::{Page, Primitive},
};
use font::SubsetFont;

const POINTS_PER_MM: f64 = 72.0 / 25.4;
/// Readers accept pages of up to 14400 points.
const LARGEST_SIDE: f64 = 5080.0;
const COMPRESSION_LEVEL: u8 = 6;

pub fn encode(page: &Page, font: &Font) -> Result<Vec<u8>, EncodeError> {
    if page.width > LARGEST_SIDE || page.height > LARGEST_SIDE {
        return Err(EncodeError::PageTooLarge { limit: LARGEST_SIDE });
    }
    let texts = page.items.iter().filter_map(|item| match item {
        Primitive::Text(text) => Some(text.content.as_str()),
        _ => None,
    });
    let subset = SubsetFont::of(font, texts)?;

    let [catalog, pages, sheet, contents, info] = [1, 2, 3, 4, 5].map(Ref::new);
    let font_ids @ [font_id, ..] = [6, 7, 8, 9, 10, 11].map(Ref::new);
    let mut pdf = Pdf::new();
    pdf.catalog(catalog).pages(pages);
    pdf.pages(pages).kids([sheet]).count(1);
    pdf.document_info(info).creator(TextStr("allsmith"));

    subset.write(&mut pdf, font, font_ids);
    let mut writer = pdf.page(sheet);
    let size = [page.width, page.height].map(|side| (side * POINTS_PER_MM) as f32);
    writer.parent(pages).media_box(Rect::new(0.0, 0.0, size[0], size[1])).contents(contents);
    writer.resources().fonts().pair(Name(content::FONT), font_id);
    writer.finish();

    let drawn = compress_to_vec_zlib(&content::write(page, font, &subset), COMPRESSION_LEVEL);
    pdf.stream(contents, &drawn).filter(Filter::FlateDecode);
    Ok(pdf.finish())
}
