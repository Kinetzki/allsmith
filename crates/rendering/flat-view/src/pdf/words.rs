//! Lets programs search a PDF. KiCad's font consists of strokes, so nothing that is drawn holds a letter. The letters
//! are added over the strokes, in fonts in which nothing can be seen.

use std::{collections::BTreeSet, iter::repeat_n};

use allsmith_electronics_model::{Angle, Bounds, Frame, Length, Patch, Point, TextStyle};
use pdf_writer::{
    Content, Finish, Name, Pdf, Rect, Ref, Str,
    types::{SystemInfo, UnicodeCmap},
};

/// Width and height of every letter in the units of its font.
const LETTER: f32 = 1000.0;
const NOTHING: Name = Name(b"nothing");
const SYSTEM_INFO: SystemInfo = SystemInfo { registry: Str(b"Adobe"), ordering: Str(b"UCS"), supplement: 0 };

/// Puts each line of a text over the strokes that show it.
pub fn write(content: &mut Content, text: &str, angle: Angle, strokes: &[Patch]) {
    let (level, turned) = (Frame::new(Point::ORIGIN, -angle), Frame::new(Point::ORIGIN, angle));
    let [cos, sin] = angle.direction();
    let mut strokes = strokes.iter().map(|stroke| stroke.placed(&level));
    for line in text.split('\n') {
        let of_line: Vec<Patch> = strokes.by_ref().take(TextStyle::PAGE.patches(line).len()).collect();
        let Some(bounds) = Bounds::around(&of_line) else { continue };
        let letters: Vec<char> = line.trim_matches(' ').chars().collect();
        let width = Length::from_nm(bounds.width()).mm() / letters.len() as f64;
        let height = Length::from_nm(bounds.height()).mm();
        let [x, y] = turned.point(bounds.min).mm();
        let matrix = [width * cos, width * sin, -height * sin, height * cos, x, y];
        content.begin_text().set_text_matrix(matrix.map(|value| value as f32));
        for letters in letters.chunk_by(|a, b| block(*a) == block(*b)) {
            let [first, ..] = letters else { continue };
            let codes: Vec<u8> = letters.iter().map(|letter| code(*letter)).collect();
            content.set_font(Name(font_name(*first).as_bytes()), 1.0).show(Str(&codes));
        }
        content.end_text();
    }
}

/// The fonts for these letters, with their names.
pub fn write_fonts(pdf: &mut Pdf, letters: &BTreeSet<char>, next: &mut Ref) -> Vec<(String, Ref)> {
    let shape = next.bump();
    let mut nothing = Content::new();
    nothing.start_shape_glyph(LETTER, 0.0, 0.0, LETTER, LETTER);
    pdf.stream(shape, &nothing.finish());

    let letters: Vec<char> = letters.iter().copied().collect();
    let fonts = letters.chunk_by(|a, b| block(*a) == block(*b)).filter_map(|letters| {
        let (first, last) = (*letters.first()?, *letters.last()?);
        let (font, meaning) = (next.bump(), next.bump());
        let count = usize::from(code(last) - code(first)) + 1;
        let mut writer = pdf.type3_font(font);
        writer.bbox(Rect::new(0.0, 0.0, LETTER, LETTER));
        writer.matrix([1.0 / LETTER, 0.0, 0.0, 1.0 / LETTER, 0.0, 0.0]);
        writer.first_char(code(first)).last_char(code(last)).widths(repeat_n(LETTER, count));
        writer.encoding_custom().differences().consecutive(code(first), repeat_n(NOTHING, count));
        writer.char_procs().pair(NOTHING, shape);
        writer.to_unicode(meaning);
        writer.finish();
        let mut meanings = UnicodeCmap::new(Name(b"letters"), SYSTEM_INFO);
        letters.iter().for_each(|letter| meanings.pair(code(*letter), *letter));
        pdf.cmap(meaning, &meanings.finish());
        Some((font_name(first), font))
    });
    fonts.collect()
}

/// A font has room for 256 letters. Each holds those that differ in the last byte of their number only.
fn block(letter: char) -> u32 {
    u32::from(letter) >> 8
}

fn code(letter: char) -> u8 {
    let [.., code] = u32::from(letter).to_be_bytes();
    code
}

fn font_name(letter: char) -> String {
    format!("U{:X}", block(letter))
}
