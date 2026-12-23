//! Text that tries to be more than text.

use allsmith_drawing_exporter::{to_dxf, to_pdf};
use ttf_parser::{Face, GlyphId};

use crate::{dxf_reader, pdf_reader, sheets::*};

#[test]
fn t_drawexp_02_hostile_text_is_shown_literally() {
    for (text, shown) in [
        ("Plate (left) ((", "Plate (left) (("),
        (") Tj ET (", ") Tj ET ("),
        (r"C:\parts\new", r"C:\parts\new"),
        (r"ends with \", r"ends with \"),
        (r"\U+0041 \P {\fArial;x}", r"\U+0041 \P {\fArial;x}"),
        ("two\nlines", "two lines"),
        ("two\r\nlines", "two lines"),
        ("x\r\n  0\r\nLINE\r\n  8\r\nEVIL", "x   0 LINE   8 EVIL"),
        ("tab\there\u{0}\u{1b}\u{7f}\u{85}.", "tab here ."),
        ("%%d %%c 50%% ^J ^ ^^", "%%d %%c 50%% ^J ^ ^^"),
        ("<</Type/Catalog>> endstream", "<</Type/Catalog>> endstream"),
        ("Größe Übermaß ÅÉñ", "Größe Übermaß ÅÉñ"),
        ("Диаметр ⌀10 ±0,1 °", "Диаметр ⌀10 ±0,1 °"),
        ("Πλάκα ≤ 5 µm", "Πλάκα ≤ 5 µm"),
    ] {
        let mut sheet = plate_at(1.0);
        let title = &mut sheet.title_block;
        for field in [&mut title.title, &mut title.number, &mut title.author, &mut title.material] {
            *field = text.to_owned();
        }
        sheet.views[0].name = text.to_owned();

        let page = pdf_reader::read(&to_pdf(&sheet).unwrap());
        let count = page.texts.iter().filter(|found| found.content == shown).count();
        assert_eq!(count, 5, "{text:?} in the PDF: {:?}", page.contents());
        assert!(!page.text(shown).glyphs.contains(&0), "{text:?} has a picture for every character");

        let plain = dxf_reader::read(&to_dxf(&plate_at(1.0)).unwrap());
        let dxf = dxf_reader::read(&to_dxf(&sheet).unwrap());
        assert_eq!(dxf.texts().iter().filter(|found| *found == shown).count(), 5, "{text:?} in the DXF");
        let lines = |dxf: &dxf_reader::Dxf| dxf.entities.iter().filter(|entity| entity.kind != "TEXT").count();
        assert_eq!(lines(&dxf), lines(&plain), "{text:?} adds no entity");
        assert_eq!(dxf.layers.len(), plain.layers.len());
    }
}

/// The font has no Chinese, so readers see boxes there but still find the right text.
#[test]
fn t_drawexp_02_characters_without_a_picture_keep_their_meaning() {
    let mut sheet = empty_sheet();
    sheet.title_block.title = "図面 µ μ".to_owned();
    let page = pdf_reader::read(&to_pdf(&sheet).unwrap());
    assert_eq!(page.text("図面 µ μ").glyphs[..2], [0, 0]);
    assert!(dxf_reader::read(&to_dxf(&sheet).unwrap()).texts().contains(&"図面 µ μ".to_owned()));
}

/// The embedded subset must hold real outlines under the new glyph numbers.
#[test]
fn t_drawexp_02_the_embedded_font_draws_the_text() {
    let mut sheet = empty_sheet();
    sheet.title_block.title = "⌀8 Größe".to_owned();
    let bytes = to_pdf(&sheet).unwrap();
    assert!(bytes.len() < 60_000, "{} bytes for a small subset", bytes.len());
    let page = pdf_reader::read(&bytes);
    let embedded = Face::parse(&page.font_file, 0).expect("a readable font");
    let original = Face::parse(include_bytes!("../../assets/DejaVuSansCondensed.ttf"), 0).unwrap();
    let title = page.text("⌀8 Größe");
    for (glyph, character) in title.glyphs.iter().zip(title.content.chars()) {
        let expected = original.glyph_index(character).unwrap();
        assert_eq!(
            embedded.glyph_bounding_box(GlyphId(*glyph)),
            original.glyph_bounding_box(expected),
            "outline of {character}"
        );
        assert_eq!(embedded.glyph_hor_advance(GlyphId(*glyph)), original.glyph_hor_advance(expected));
    }
}

/// The cell is 130 mm wide. The window's `fitText.test.ts` expects the same, so that the sheet on
/// the screen looks like the export.
#[test]
fn t_drawexp_02_long_texts_shrink_and_then_get_cut() {
    let bracket = "Mounting bracket for the front wheel of the trailer, left side";
    let cyrillic = "Кронштейн переднего колеса прицепа, левый, оцинкованный";
    for (title, shown, width) in [
        ("Bearing cap".to_owned(), "Bearing cap".to_owned(), 36.94),
        (bracket.to_owned(), bracket.to_owned(), 127.0),
        ("A very long title ".repeat(12), format!("{}…", "A very long title ".repeat(4)), 126.28),
        (format!("{cyrillic} и окрашенный"), format!("{cyrillic}…"), 126.05),
        ("取付ブラケット".repeat(10), format!("{}取付ブラケッ…", "取付ブラケット".repeat(7)), 125.93),
    ] {
        let mut sheet = empty_sheet();
        sheet.title_block.title = title;
        let page = pdf_reader::read(&to_pdf(&sheet).unwrap());
        let actual = page.text(&shown).width;
        assert!((actual - width).abs() < 0.01, "{shown:?} is {actual} mm wide");
    }
}
