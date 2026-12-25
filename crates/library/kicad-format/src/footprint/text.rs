//! Texts on the layers of footprints and boards.

use std::borrow::Cow;

use allsmith_electronics_model::{
    Angle, CopperLayer, Frame, Horizontal, Layer, LayerDrawing, LayerText, Length, Point, Shape, Side, TextStyle,
};

use super::{EDITOR, drawing::USUAL_WIDTH};
use crate::{
    KicadError,
    effects::Effects,
    geometry::{closed, dot},
    left_out::LeftOuts,
    reader::List,
    stroke,
    text_box::{Margins, lay_out},
};

/// Of text boxes that name no margins, as a part of the height of the letters.
const USUAL_MARGIN: f64 = 0.75;
/// Of a text that KiCad leaves standing on its head. Ours never do in a footprint.
pub(crate) const ON_ITS_HEAD: &str = "texts that stand on their head";

/// Where a text or a field stands and how it is written.
#[derive(Clone, Copy)]
pub(crate) struct Standing {
    pub layer: Layer,
    pub at: Point,
    /// As KiCad draws it.
    pub angle: Angle,
    pub effects: Effects,
}

impl Standing {
    /// As KiCad has it for what a file does not say.
    pub fn on(layer: Layer) -> Self {
        Self { layer, at: Point::ORIGIN, angle: Angle::ZERO, effects: Effects::default() }
    }

    /// Within a footprint that is turned by this angle.
    pub fn read(
        layer: Layer,
        turned_by: Angle,
        list: &mut List<'_, '_>,
        left_out: &mut LeftOuts,
    ) -> Result<Self, KicadError> {
        let mut standing = Self::on(layer);
        let mut on_board = Angle::ZERO;
        let mut is_upright = true;
        let mut is_hidden = false;
        while let Some(mut item) = list.next_list()? {
            match item.name() {
                "at" => {
                    standing.at = item.point(EDITOR)?;
                    while let Some(word) = item.next_word()? {
                        if word.is("unlocked") {
                            is_upright = false;
                        } else {
                            on_board = item.as_angle(word)?;
                        }
                    }
                }
                "layer" => standing.layer = read_layer(&mut item, left_out)?.unwrap_or(layer),
                "hide" => is_hidden = item.yes()?,
                "unlocked" => is_upright = !item.yes()?,
                "effects" => standing.effects = Effects::read(&mut item, EDITOR, left_out)?,
                "locked" | "uuid" | "tstamp" | "render_cache" => {}
                _ => left_out.add_unknown(&item),
            }
        }
        standing.effects.is_hidden |= is_hidden;
        if is_upright {
            on_board = upright(on_board);
        } else if on_board.is_on_its_head() && !standing.is_hidden() {
            left_out.add(ON_ITS_HEAD, list);
        }
        standing.angle = on_board - turned_by;
        Ok(standing)
    }

    pub fn is_hidden(&self) -> bool {
        self.effects.is_hidden
    }

    /// Whether the text reads right for someone who looks at its side of the board. All of ours do, while KiCad
    /// mirrors a text or not as it is told.
    pub fn reads_right(&self) -> bool {
        self.effects.is_mirrored == (self.layer.side() == Some(Side::Back))
    }

    pub fn with(&self, text: String) -> LayerText {
        LayerText { layer: self.layer, text, place: self.effects.placed(self.at, self.angle, EDITOR) }
    }

    /// The strokes of the text as KiCad leaves them, for one that does not read right. A mirrored one is seen in a
    /// mirror that stands upright at its anchor.
    pub fn strokes(&self, text: &str, list: &mut List<'_, '_>) -> Result<Vec<LayerDrawing>, KicadError> {
        list.draws(text)?;
        let style = self.effects.style(EDITOR);
        let frame = Frame::new(self.at, self.angle);
        let along = if self.effects.is_mirrored { -1 } else { 1 };
        let mut lines: Vec<Vec<Point>> = Vec::new();
        for patch in style.patches(text) {
            let mut piece = patch.core.iter().map(|point| frame.point(Point::nm(along * point.x, point.y)));
            let Some(start) = piece.next() else { continue };
            match lines.last_mut() {
                Some(line) if line.last() == Some(&start) => line.extend(piece),
                _ => lines.push(std::iter::once(start).chain(piece).collect()),
            }
        }
        let drawing = |points: Vec<Point>| {
            let shape = if let [only] = points.as_slice() { dot(*only) } else { Shape::Lines { points } };
            LayerDrawing { layer: self.layer, shape, width: style.pen, filled: false }
        };
        Ok(lines.into_iter().map(drawing).collect())
    }
}

/// KiCad turns a text that would stand on its head by half a turn, unless it is told not to.
fn upright(angle: Angle) -> Angle {
    if angle.is_on_its_head() { angle + Angle::from_degrees(180) } else { angle }
}

/// The words of a text, which the mark of a locked one may precede.
pub(crate) fn read_words<'a>(list: &mut List<'_, 'a>) -> Result<Cow<'a, str>, KicadError> {
    let word = list.word()?;
    Ok(if word.is("locked") { list.word()? } else { word }.text())
}

pub(crate) fn read_layer(list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<Option<Layer>, KicadError> {
    let layer = list.word()?.raw().parse().ok();
    if layer.is_none() {
        left_out.add("unknown layers", list);
    }
    if list.next_word()?.is_some_and(|word| word.is("knockout")) {
        left_out.add("texts cut out of their background", list);
    }
    Ok(layer)
}

/// A text in a box, without the places of its corners.
pub(crate) struct TextBox {
    pub standing: Standing,
    margins: Option<Margins>,
    width: Length,
    has_border: bool,
}

impl TextBox {
    /// What follows the words. `takes` reads the corners.
    pub fn read(
        list: &mut List<'_, '_>,
        left_out: &mut LeftOuts,
        takes: &mut dyn FnMut(&mut List<'_, '_>) -> Result<bool, KicadError>,
    ) -> Result<Self, KicadError> {
        let standing = Standing::on(Layer::Copper(CopperLayer::FRONT));
        let mut text_box = Self { standing, margins: None, width: Length::ZERO, has_border: true };
        let standing = &mut text_box.standing;
        while let Some(mut item) = list.next_list()? {
            if takes(&mut item)? {
                continue;
            }
            match item.name() {
                "angle" => standing.angle = item.angle()?,
                "layer" => standing.layer = read_layer(&mut item, left_out)?.unwrap_or(Layer::Body(Side::Front)),
                "effects" => standing.effects = Effects::read(&mut item, EDITOR, left_out)?,
                "margins" => text_box.margins = Some(item.margins(EDITOR)?),
                "stroke" => {
                    let width = stroke::width(&mut item, EDITOR, left_out)?;
                    text_box.width = width.unwrap_or_default().max(Length::ZERO);
                }
                "border" => text_box.has_border = item.yes()?,
                "knockout" => left_out.add_if_set("texts cut out of their background", &mut item)?,
                "locked" | "uuid" | "tstamp" | "render_cache" => {}
                _ => left_out.add_unknown(&item),
            }
        }
        // Its lines would cut the board, which they do not in KiCad.
        if text_box.has_border && text_box.standing.layer == Layer::Edge {
            left_out.add("borders of texts on the edge", list);
            text_box.has_border = false;
        }
        Ok(text_box)
    }

    /// The text broken into lines where KiCad breaks it, and where it stands.
    pub fn lay_out(
        &self,
        text: &str,
        corners: &[Point],
        list: &mut List<'_, '_>,
    ) -> Result<Option<(Standing, String)>, KicadError> {
        list.draws(text)?;
        let effects = &self.standing.effects;
        let letters = effects.size.height.nm() as f64 * USUAL_MARGIN;
        let usual = Margins::all(Length::from_nm((self.width.nm() as f64 / 2.0 + letters).round() as i64));
        let style = effects.style(EDITOR);
        // A mirrored text runs the other way from its anchor, which KiCad puts on the opposite side for that.
        let horizontal = if effects.is_mirrored { opposite(style.horizontal) } else { style.horizontal };
        let style = TextStyle { horizontal, ..style };
        let laid_out = lay_out(text, corners, self.standing.angle, style, self.margins.unwrap_or(usual));
        Ok(laid_out.map(|(text, at)| (Standing { at, ..self.standing }, text)))
    }

    /// The lines around it.
    pub fn border(&self, corners: Vec<Point>) -> Option<LayerDrawing> {
        let shape = closed(corners).filter(|_| self.has_border)?;
        let width = if self.width == Length::ZERO { USUAL_WIDTH } else { self.width };
        Some(LayerDrawing { layer: self.standing.layer, shape, width, filled: false })
    }
}

fn opposite(side: Horizontal) -> Horizontal {
    match side {
        Horizontal::Left => Horizontal::Right,
        Horizontal::Center => Horizontal::Center,
        Horizontal::Right => Horizontal::Left,
    }
}
