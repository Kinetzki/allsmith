//! The font of drawings and of text on bodies: its widths and the outlines of its letters. Nothing here performs I/O.

mod outlines;

use thiserror::Error;
use ttf_parser::{Face, GlyphId, Rect};

pub use outlines::{Area, Letter, Outline, Piece, Point2};

/// DejaVu Sans Condensed has the drawing signs (⌀, °, ±) that the standard PDF fonts lack, and
/// covers Latin, Greek and Cyrillic. It has Hebrew and Arabic letters too, but text is drawn from
/// left to right without joining them, so those languages do not read right.
pub const DATA: &[u8] = include_bytes!("../assets/DejaVuSansCondensed.ttf");

/// Signs that the font lacks, each with one that it has and that looks the same.
const TWINS: [(char, char); 2] = [('⌴', '⊔'), ('⌵', '∨')];

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("the built-in font is damaged: {0}")]
pub struct Damaged(String);

/// Characters that the font does not have, each one once.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("the font has no {}", named(.0))]
pub struct Missing(pub Vec<char>);

/// Control characters by their number, because nobody could see them.
fn named(characters: &[char]) -> String {
    let name = |character: &char| match character.is_control() {
        true => format!("U+{:04X}", u32::from(*character)),
        false => format!("\"{character}\""),
    };
    characters.iter().map(name).collect::<Vec<_>>().join(", ")
}

pub struct Font {
    face: Face<'static>,
    units_per_em: f64,
    capital_height: f64,
}

impl Font {
    pub fn embedded() -> Result<Self, Damaged> {
        let face = Face::parse(DATA, 0).map_err(|error| Damaged(error.to_string()))?;
        let units_per_em = f64::from(face.units_per_em());
        let capital = face.glyph_index('H').and_then(|glyph| face.glyph_bounding_box(glyph));
        let capital = capital.ok_or_else(|| Damaged("it has no H".to_owned()))?;
        Ok(Self { face, units_per_em, capital_height: f64::from(capital.y_max) })
    }

    /// The character's glyph, or the font's empty box when it has none.
    pub fn glyph(&self, character: char) -> u16 {
        let drawn = TWINS.iter().find(|(sign, _)| *sign == character).map_or(character, |(_, twin)| *twin);
        self.face.glyph_index(drawn).map_or(0, |glyph| glyph.0)
    }

    /// Advance in thousandths of the font size.
    pub fn advance(&self, glyph: u16) -> f64 {
        f64::from(self.face.glyph_hor_advance(GlyphId(glyph)).unwrap_or(0)) * 1000.0 / self.units_per_em
    }

    /// The font size at which capitals are `height` tall.
    pub fn size_for(&self, height: f64) -> f64 {
        height * self.units_per_em / self.capital_height
    }

    /// Width of a line of text whose capitals are `height` tall.
    pub fn width(&self, text: &str, height: f64) -> f64 {
        let advances: f64 = text.chars().map(|character| self.advance(self.glyph(character))).sum();
        advances / 1000.0 * self.size_for(height)
    }

    /// The letters of a line of text whose capitals are `height` tall. It starts at 0 and stands on the X axis.
    pub fn outlines(&self, text: &str, height: f64) -> Result<Vec<Letter>, Missing> {
        let mut missing = Vec::new();
        for character in text.chars().filter(|character| self.glyph(*character) == 0) {
            if !missing.contains(&character) {
                missing.push(character);
            }
        }
        if !missing.is_empty() {
            return Err(Missing(missing));
        }
        let scale = height / self.capital_height;
        let mut start = 0.0;
        let letters = text.chars().map(|character| {
            let glyph = self.glyph(character);
            let areas = outlines::areas(&self.face, GlyphId(glyph), scale, start);
            start += self.advance(glyph) / 1000.0 * self.size_for(height);
            Letter { character, areas }
        });
        Ok(letters.collect())
    }

    pub fn metrics(&self) -> FontMetrics {
        let scale = 1000.0 / self.units_per_em;
        let Rect { x_min, y_min, x_max, y_max } = self.face.global_bounding_box();
        FontMetrics {
            bounds: [x_min, y_min, x_max, y_max].map(|value| f64::from(value) * scale),
            ascender: f64::from(self.face.ascender()) * scale,
            descender: f64::from(self.face.descender()) * scale,
            capital_height: self.capital_height * scale,
        }
    }
}

/// In thousandths of the font size.
pub struct FontMetrics {
    pub bounds: [f64; 4],
    pub ascender: f64,
    pub descender: f64,
    pub capital_height: f64,
}
