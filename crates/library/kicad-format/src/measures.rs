//! KiCad's numbers as measures of ours.

use allsmith_electronics_model::{Angle, Length, Point, Ratio, Size, limits::MAX_DISTANCE};

use crate::{
    KicadError,
    reader::{List, Word},
};

/// The files of KiCad's editors differ in how fine they count and where y points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Editor {
    /// Steps of 100 nm, y up.
    Symbols,
    /// Whole nanometres, y down.
    Footprints,
}

impl Editor {
    /// How finely it counts.
    pub const fn step(self) -> Length {
        match self {
            Self::Symbols => Length::from_nm(100),
            Self::Footprints => Length::from_nm(1),
        }
    }

    /// Rounded as KiCad does, so that ends of pins and wires still meet.
    fn length(self, mm: f64) -> Length {
        Length::from_nm(match self {
            Self::Symbols => (mm * 1e4).round() as i64 * self.step().nm(),
            Self::Footprints => (mm * 1e6).round() as i64,
        })
    }

    fn point(self, x: Length, y: Length) -> Point {
        match self {
            Self::Symbols => Point::nm(x.nm(), y.nm()),
            Self::Footprints => Point::nm(x.nm(), -y.nm()),
        }
    }
}

impl List<'_, '_> {
    /// Nothing on a page or board is longer or further away than a metre.
    pub fn length(&mut self, editor: Editor) -> Result<Length, KicadError> {
        let word = self.word()?;
        self.as_length(word, editor)
    }

    pub fn as_length(&self, word: Word<'_>, editor: Editor) -> Result<Length, KicadError> {
        let mm = self.as_number(word)?;
        if mm.abs() > MAX_DISTANCE.mm() {
            return Err(self.error_at(word, format!("{mm} mm is more than the {} mm allowed", MAX_DISTANCE.mm())));
        }
        Ok(editor.length(mm))
    }

    pub fn point(&mut self, editor: Editor) -> Result<Point, KicadError> {
        let (x, y) = (self.length(editor)?, self.length(editor)?);
        Ok(editor.point(x, y))
    }

    /// Width, then height.
    pub fn size(&mut self, editor: Editor) -> Result<Size, KicadError> {
        Ok(Size::new(self.length(editor)?, self.length(editor)?))
    }

    /// In degrees. Zero when the list ends before it. Turns are counterclockwise in every file.
    pub fn angle(&mut self) -> Result<Angle, KicadError> {
        self.next_word()?.map_or(Ok(Angle::ZERO), |word| self.as_angle(word))
    }

    pub fn as_angle(&self, word: Word<'_>) -> Result<Angle, KicadError> {
        let degrees = self.as_number(word)?;
        Angle::try_from(degrees).map_err(|error| self.error_at(word, format!("an angle {error}")))
    }

    pub fn ratio(&mut self) -> Result<Ratio, KicadError> {
        let number = self.number()?;
        Ratio::try_from(number).map_err(|error| self.error(format!("a ratio {error}")))
    }
}
