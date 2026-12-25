//! Writes the pages of a circuit as a PDF.

mod paths;
mod words;

use std::collections::BTreeSet;

use allsmith_electronics_state::CircuitState;
use miniz_oxide::deflate::compress_to_vec_zlib;
use pdf_writer::{
    Content, Filter, Finish, Name, Pdf, Rect, Ref, TextStr,
    types::{LineCapStyle, LineJoinStyle},
};

use crate::{
    page::{self, Sheet},
    parallel,
};

const POINTS_PER_MM: f64 = 72.0 / 25.4;
const COMPRESSION_LEVEL: u8 = 6;

pub fn write(state: &CircuitState) -> Vec<u8> {
    let pages = &state.circuit.pages;
    let sheets = pages.iter().map(|page| page::lay_out(state, page)).collect();
    let drawn = parallel::map(sheets, |sheet| draw(&sheet));

    let mut next = Ref::new(1);
    let [catalog, tree, outline, info] = [(); 4].map(|()| next.bump());
    let mut pdf = Pdf::new();
    pdf.catalog(catalog).pages(tree).outlines(outline);
    pdf.document_info(info).title(TextStr(&state.circuit.name)).creator(TextStr("allsmith"));

    let mut titles = Vec::with_capacity(pages.len());
    let mut letters = BTreeSet::new();
    for (page, (content, used)) in pages.iter().zip(drawn) {
        let [sheet, contents] = [(); 2].map(|()| next.bump());
        let [width, height] = [page.size.width, page.size.height].map(|side| (side.mm() * POINTS_PER_MM) as f32);
        pdf.page(sheet).parent(tree).media_box(Rect::new(0.0, 0.0, width, height)).contents(contents);
        pdf.stream(contents, &content).filter(Filter::FlateDecode);
        titles.push((sheet, page.name.as_str()));
        letters.extend(used);
    }
    let fonts = words::write_fonts(&mut pdf, &letters, &mut next);
    let mut sheets = pdf.pages(tree);
    sheets.kids(titles.iter().map(|(sheet, _)| *sheet)).count(titles.len() as i32);
    sheets.resources().fonts().pairs(fonts.iter().map(|(name, font)| (Name(name.as_bytes()), *font)));
    sheets.finish();
    write_titles(&mut pdf, outline, &titles, &mut next);
    pdf.finish()
}

/// The content of a sheet in PDF's own language, compressed, and the characters on it.
fn draw(sheet: &Sheet) -> (Vec<u8>, BTreeSet<char>) {
    let mut content = Content::new();
    let mut letters = BTreeSet::new();
    let scale = POINTS_PER_MM as f32;
    content.transform([scale, 0.0, 0.0, scale, 0.0, 0.0]);
    content.set_line_cap(LineCapStyle::RoundCap).set_line_join(LineJoinStyle::RoundJoin);
    for (color, figures) in sheet.figures() {
        let [red, green, blue, _] = color.map(|channel| f32::from(channel) / 255.0);
        content.set_stroke_rgb(red, green, blue).set_fill_rgb(red, green, blue);
        for figure in figures {
            paths::draw(&mut content, &figure.patches);
            if let Some((text, angle)) = &figure.words {
                words::write(&mut content, text, *angle, &figure.patches);
                letters.extend(text.chars());
            }
        }
    }
    (compress_to_vec_zlib(&content.finish(), COMPRESSION_LEVEL), letters)
}

/// The names of the pages, which viewers list beside them.
fn write_titles(pdf: &mut Pdf, outline: Ref, titles: &[(Ref, &str)], next: &mut Ref) {
    let first = *next;
    let mut last = None;
    for (index, (sheet, name)) in titles.iter().enumerate() {
        let id = next.bump();
        let mut title = pdf.outline_item(id);
        title.title(TextStr(name)).parent(outline);
        if let Some(before) = last.replace(id) {
            title.prev(before);
        }
        if index + 1 < titles.len() {
            title.next(id.next());
        }
        title.dest().page(*sheet).fit();
    }
    let mut outline = pdf.outline(outline);
    if let Some(last) = last {
        outline.first(first).last(last).count(titles.len() as i32);
    }
}
