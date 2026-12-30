use std::collections::BTreeSet;

use allsmith_lettering::{DATA, Font};
use miniz_oxide::deflate::compress_to_vec_zlib;
use pdf_writer::{
    Filter, Finish, Name, Pdf, Rect, Ref, Str,
    types::{CidFontType, FontFlags, SystemInfo, UnicodeCmap},
};
use subsetter::{GlyphRemapper, subset};

use super::COMPRESSION_LEVEL;
use crate::EncodeError;

const SYSTEM_INFO: SystemInfo<'static> =
    SystemInfo { registry: Str(b"Adobe"), ordering: Str(b"Identity"), supplement: 0 };

/// The part of the font that one document uses.
///
/// Every character gets a code of its own, even where several share a glyph such as the box for
/// missing ones. That way readers can search and copy exactly what was written.
pub struct SubsetFont {
    characters: Vec<Coded>,
    file: Vec<u8>,
}

/// Its code is its position plus one. Code 0 is reserved for a missing character.
struct Coded {
    character: char,
    /// Number of the glyph within the subset.
    glyph: u16,
    advance: f32,
}

impl SubsetFont {
    pub fn of<'a>(font: &Font, texts: impl Iterator<Item = &'a str>) -> Result<Self, EncodeError> {
        let used: BTreeSet<char> = texts.flat_map(str::chars).collect();
        if used.len() >= usize::from(u16::MAX) {
            return Err(EncodeError::Failed("the sheet uses too many different characters".to_owned()));
        }
        let mut glyphs = GlyphRemapper::new();
        let characters = used.into_iter().map(|character| {
            let glyph = font.glyph(character);
            Coded { character, glyph: glyphs.remap(glyph), advance: font.advance(glyph) as f32 }
        });
        let characters = characters.collect();
        let file = subset(DATA, 0, &glyphs)
            .map_err(|error| EncodeError::Failed(format!("the built-in font could not be embedded: {error}")))?;
        Ok(Self { characters, file })
    }

    /// Two bytes per character.
    pub fn encode(&self, text: &str) -> Vec<u8> {
        let code = |character| {
            let position = self.characters.binary_search_by_key(&character, |coded| coded.character);
            position.map_or(0, |position| position as u16 + 1)
        };
        text.chars().flat_map(|character| code(character).to_be_bytes()).collect()
    }

    /// Writes the font's objects. A page refers to the first of the ids.
    pub fn write(&self, pdf: &mut Pdf, font: &Font, ids: [Ref; 6]) {
        let [font_id, cid_font, descriptor, unicode, glyph_map, file] = ids;
        let name = format!("{}+DejaVuSansCondensed", self.tag());
        let name = Name(name.as_bytes());

        pdf.type0_font(font_id)
            .base_font(name)
            .encoding_predefined(Name(b"Identity-H"))
            .descendant_font(cid_font)
            .to_unicode(unicode);

        let mut writer = pdf.cid_font(cid_font);
        writer.subtype(CidFontType::Type2).base_font(name).system_info(SYSTEM_INFO).font_descriptor(descriptor);
        writer.default_width(0.0).cid_to_gid_map_stream(glyph_map);
        writer.widths().consecutive(1, self.characters.iter().map(|coded| coded.advance));
        writer.finish();
        let missing = std::iter::once(0);
        let glyphs = missing.chain(self.characters.iter().map(|coded| coded.glyph));
        pdf.stream(glyph_map, &glyphs.flat_map(u16::to_be_bytes).collect::<Vec<_>>());

        let metrics = font.metrics();
        let [left, bottom, right, top] = metrics.bounds.map(|value| value as f32);
        pdf.font_descriptor(descriptor)
            .name(name)
            .flags(FontFlags::SYMBOLIC)
            .bbox(Rect::new(left, bottom, right, top))
            .italic_angle(0.0)
            .ascent(metrics.ascender as f32)
            .descent(metrics.descender as f32)
            .cap_height(metrics.capital_height as f32)
            .stem_v(80.0)
            .font_file2(file);

        let mut cmap = UnicodeCmap::new(Name(b"allsmith-unicode"), SYSTEM_INFO);
        for (coded, code) in self.characters.iter().zip(1u16..) {
            cmap.pair(code, coded.character);
        }
        pdf.cmap(unicode, &cmap.finish());

        let compressed = compress_to_vec_zlib(&self.file, COMPRESSION_LEVEL);
        let mut stream = pdf.stream(file, &compressed);
        stream.filter(Filter::FlateDecode).pair(Name(b"Length1"), self.file.len() as i32);
        stream.finish();
    }

    /// Six capitals that differ between subsets, as the standard asks for.
    fn tag(&self) -> String {
        let characters = self.characters.iter().map(|coded| u32::from(coded.character));
        let mut hash = characters.fold(5381u32, |hash, character| hash.wrapping_mul(33) ^ character);
        let letters = (0..6).map(|_| {
            let letter = b'A' + (hash % 26) as u8;
            hash /= 26;
            char::from(letter)
        });
        letters.collect()
    }
}
