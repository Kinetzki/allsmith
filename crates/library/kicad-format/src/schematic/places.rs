//! Where things stand on a sheet.

use allsmith_electronics_model::{Length, Point, Size, Turn};

use crate::{
    KicadError,
    reader::{List, shortened},
};

/// 50 mil, on which symbols and wires lie in KiCad and in our editor.
pub(crate) const GRID: i64 = 1_270_000;
/// KiCad's schematics count in steps of 100 nm.
const STEP: i64 = 100;
const STEPS_PER_MM: f64 = 1e4;

/// How far the upper edge of a page, from which KiCad counts y downwards, lies above the origin in our lower left
/// corner. The height is rounded down to the grid, so that what lies on KiCad's grid also lies on ours.
pub(crate) fn upper_edge(page_height: Length) -> Length {
    Length::from_nm(page_height.nm().div_euclid(GRID) * GRID)
}

/// A place that is seen from KiCad's origin, as seen from ours.
pub(super) fn on_page(spot: Point, page: Size) -> Point {
    spot + Point::nm(0, upper_edge(page.height).nm())
}

impl List<'_, '_> {
    /// A place as seen from KiCad's origin in the upper left corner of the page, with y pointing up.
    pub(super) fn spot(&mut self) -> Result<Point, KicadError> {
        let (right, down) = (self.distance()?, self.distance()?);
        Ok(Point::nm(right.nm(), -down.nm()))
    }

    pub(super) fn distance(&mut self) -> Result<Length, KicadError> {
        // KiCad counts in 32 bits, and takes the last number for one that lies beyond.
        let steps = (self.number()? * STEPS_PER_MM).round() as i32;
        Ok(Length::from_nm(i64::from(steps) * STEP))
    }

    /// Of a unit or body style.
    pub(super) fn count(&mut self) -> Result<u32, KicadError> {
        let word = self.word()?;
        word.raw().parse().map_err(|_| self.error_at(word, format!("`{}` is not a count", shortened(word.raw()))))
    }

    /// KiCad does not tell apart small and large letters in ids.
    pub(super) fn id(&mut self) -> Result<String, KicadError> {
        Ok(self.word()?.raw().to_lowercase())
    }

    /// The angle of something that KiCad only turns in quarters.
    pub(super) fn turn(&mut self) -> Result<Turn, KicadError> {
        let word = self.word()?;
        let quarters = self.as_angle(word)?.quarters();
        quarters.ok_or_else(|| self.error_at(word, "the angle has to be 0, 90, 180 or 270"))
    }
}
