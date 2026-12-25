//! How KiCad says a text looks: `(effects (font (size 1 1) (thickness 0.15)) (justify left) (hide yes))`.

use allsmith_electronics_model::{Angle, Horizontal, Length, Point, Size, TextPlace, TextStyle, Vertical};

use crate::{KicadError, left_out::LeftOuts, measures::Editor, reader::List};

/// 50 mil.
pub(crate) const USUAL_SIZE: Length = Length::from_um(1270);
/// Of texts on pages that name none: 6 mil.
const PAGE_PEN: Length = Length::from_nm(152_400);
/// KiCad's name for the font that everything is written in here.
const STROKE_FONT: &str = "KiCad Font";

/// The pen of a text that names none.
pub(crate) fn usual_pen(size: Size, editor: Editor) -> Length {
    Effects { size, ..Effects::default() }.style(editor).pen
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Effects {
    pub size: Size,
    pub horizontal: Horizontal,
    pub vertical: Vertical,
    pub is_hidden: bool,
    pub is_mirrored: bool,
    pen: Length,
    is_bold: bool,
    is_italic: bool,
}

impl Default for Effects {
    fn default() -> Self {
        Self {
            size: Size::square(USUAL_SIZE),
            horizontal: Horizontal::Center,
            vertical: Vertical::Center,
            is_hidden: false,
            is_mirrored: false,
            pen: Length::ZERO,
            is_bold: false,
            is_italic: false,
        }
    }
}

impl Effects {
    pub fn read(list: &mut List<'_, '_>, editor: Editor, left_out: &mut LeftOuts) -> Result<Self, KicadError> {
        let mut effects = Self::default();
        while let Some(mut item) = list.next_list()? {
            match item.name() {
                "font" => effects.read_font(&mut item, editor, left_out)?,
                "justify" => effects.read_anchor(&mut item, left_out)?,
                "hide" => effects.is_hidden = item.yes()?,
                "href" => left_out.add("links", &item),
                _ => left_out.add_unknown(&item),
            }
        }
        Ok(effects)
    }

    fn read_font(
        &mut self,
        list: &mut List<'_, '_>,
        editor: Editor,
        left_out: &mut LeftOuts,
    ) -> Result<(), KicadError> {
        while let Some(mut item) = list.next_list()? {
            match item.name() {
                "face" => {
                    if !matches!(item.word()?.raw(), STROKE_FONT | "") {
                        left_out.add("other fonts", &item);
                    }
                }
                "size" => {
                    let (height, width) = (item.length(editor)?, item.length(editor)?);
                    // KiCad allows nothing smaller either.
                    let least = Length::from_um(1);
                    self.size = Size::new(width.max(least), height.max(least));
                }
                "thickness" => self.pen = item.length(editor)?,
                "bold" => self.is_bold = item.yes()?,
                "italic" => self.is_italic = item.yes()?,
                "line_spacing" => {
                    if item.number()? != 1.0 {
                        left_out.add("line spacings", &item);
                    }
                }
                "color" => note_colour(&mut item, left_out)?,
                _ => left_out.add_unknown(&item),
            }
        }
        Ok(())
    }

    fn read_anchor(&mut self, list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<(), KicadError> {
        while let Some(item) = list.next_list()? {
            match item.name() {
                "left" => self.horizontal = Horizontal::Left,
                "right" => self.horizontal = Horizontal::Right,
                "top" => self.vertical = Vertical::Top,
                "bottom" => self.vertical = Vertical::Bottom,
                "mirror" => self.is_mirrored = true,
                _ => left_out.add_unknown(&item),
            }
        }
        Ok(())
    }

    /// With the pen that KiCad draws with, which is never wider than a quarter of the letters.
    pub fn style(&self, editor: Editor) -> TextStyle {
        let part = |of: Length, parts: f64| Length::from_nm((of.nm() as f64 / parts).round() as i64);
        let pen = match editor {
            // A single step is no width either.
            _ if self.pen > editor.step() => self.pen,
            _ if self.is_bold => part(self.size.width, 5.0),
            Editor::Symbols => PAGE_PEN,
            Editor::Footprints => part(self.size.width, 8.0),
        };
        TextStyle {
            size: self.size,
            pen: pen.min(part(self.size.smaller(), 4.0)),
            italic: self.is_italic,
            horizontal: self.horizontal,
            vertical: self.vertical,
        }
    }

    pub fn placed(&self, at: Point, angle: Angle, editor: Editor) -> TextPlace {
        TextPlace { at, angle, style: self.style(editor), hidden: self.is_hidden }
    }
}

/// `(color red green blue alpha)`. All zero stands for the usual colour, which is what everything gets here.
pub(crate) fn note_colour(list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<(), KicadError> {
    let mut is_usual = true;
    while let Some(part) = list.next_number()? {
        is_usual &= part == 0.0;
    }
    if !is_usual {
        left_out.add("colours", list);
    }
    Ok(())
}
