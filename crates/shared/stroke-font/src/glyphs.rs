//! The letters. `glyphs.txt` is Newstroke by Vladimir Uryvaev as KiCad 10 ships it (GPL-2.0-or-later), without the
//! ideographs. Each line holds a code point and the letter in Hershey's notation: pairs of characters that stand for
//! x and y, counted from `R`. The first pair holds the left and right border, and ` R` lifts the pen.

use std::{collections::HashMap, sync::LazyLock};

static GLYPHS: LazyLock<HashMap<char, Glyph>> = LazyLock::new(|| {
    let table = include_str!("glyphs.txt").lines().filter_map(|line| {
        let (code, notation) = line.split_once(' ')?;
        Some((char::from_u32(u32::from_str_radix(code, 16).ok()?)?, Glyph(notation.as_bytes())))
    });
    table.collect()
});

const UNKNOWN: Glyph = Glyph(b"F^K[KFYFY[K[");
const UNIT: f64 = 1.0 / 21.0;
/// From the middle of the letters' grid down to the baseline.
const BASELINE: f64 = 8.0;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Glyph(&'static [u8]);

pub(crate) fn of(character: char) -> Glyph {
    GLYPHS.get(&character).copied().unwrap_or(UNKNOWN)
}

fn value(byte: u8) -> f64 {
    f64::from(byte) - f64::from(b'R')
}

impl Glyph {
    fn pairs(self) -> impl Iterator<Item = [u8; 2]> {
        self.0.as_chunks::<2>().0.iter().copied()
    }

    /// Where the next letter starts, for a letter of size 1.
    pub(crate) fn advance(self) -> f64 {
        self.pairs().next().map_or(0.0, |[left, right]| (value(right) - value(left)) * UNIT)
    }

    /// From the left border of a letter of size 1, y down from the baseline.
    pub(crate) fn strokes(self) -> impl Iterator<Item = impl Iterator<Item = [f64; 2]>> {
        let left = self.0.first().map_or(0.0, |byte| value(*byte));
        let lines = self.0.get(2..).unwrap_or_default().as_chunks::<2>().0.split(|pair| pair == b" R");
        lines
            .filter(|line| !line.is_empty())
            .map(move |line| line.iter().map(move |[x, y]| [(value(*x) - left) * UNIT, (value(*y) - BASELINE) * UNIT]))
    }
}
