use allsmith_stroke_font::{Horizontal, Layout, Vertical};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Angle, Frame, Length, Patch, Point, Side, Size};

const HALF_TURN: Angle = Angle::from_degrees(180);

/// How a text is written. The font has one shape for every letter, drawn with a pen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct TextStyle {
    /// Width and height of a capital letter, about.
    pub size: Size,
    /// Width of the pen.
    pub pen: Length,
    #[serde(default)]
    pub italic: bool,
    #[serde(default)]
    pub horizontal: Horizontal,
    #[serde(default)]
    pub vertical: Vertical,
}

impl TextStyle {
    /// KiCad's text on schematic pages.
    pub const PAGE: Self = Self::plain(Length::from_um(1270), Length::from_nm(152_400));
    /// KiCad's text on boards.
    pub const BOARD: Self = Self::plain(Length::from_um(1000), Length::from_um(150));

    pub const fn plain(size: Length, pen: Length) -> Self {
        Self {
            size: Size::square(size),
            pen,
            italic: false,
            horizontal: Horizontal::Center,
            vertical: Vertical::Center,
        }
    }

    /// The strokes of a text around the origin, as the pen leaves them.
    pub fn patches(&self, text: &str) -> Vec<Patch> {
        let layout = Layout {
            width: self.size.width.mm(),
            height: self.size.height.mm(),
            pen: self.pen.mm(),
            italic: self.italic,
            horizontal: self.horizontal,
            vertical: self.vertical,
        };
        let strokes = allsmith_stroke_font::strokes(text, &layout);
        let pen = self.pen.nm();
        let place = |point: &[f64; 2]| Point::try_from(*point).unwrap_or_default();
        strokes
            .iter()
            .flat_map(|stroke| match stroke.as_slice() {
                [dot] => vec![Patch::disc(place(dot), pen / 2)],
                points => points.windows(2).map(|piece| Patch::line(place(&piece[0]), place(&piece[1]), pen)).collect(),
            })
            .collect()
    }
}

/// Where a text stands and how it is written. The words come from elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct TextPlace {
    pub at: Point,
    #[serde(default)]
    pub angle: Angle,
    pub style: TextStyle,
    #[serde(default)]
    pub hidden: bool,
}

impl TextPlace {
    pub fn patches(&self, text: &str) -> Vec<Patch> {
        self.placed(text, &Frame::new(self.at, self.angle))
    }

    /// The same for a text that is read from the back: mirrored left to right, then turned.
    pub fn patches_from_behind(&self, text: &str) -> Vec<Patch> {
        // The frame mirrors top to bottom, which is the same after half a turn.
        self.placed(text, &Frame::on_board(self.at, self.angle + HALF_TURN, Side::Back))
    }

    fn placed(&self, text: &str, frame: &Frame) -> Vec<Patch> {
        self.style.patches(text).iter().map(|patch| patch.placed(frame)).collect()
    }

    /// The same, but never upside down: it reads to the right or upwards.
    pub fn upright(self) -> Self {
        if !self.angle.is_on_its_head() {
            return self;
        }
        let (horizontal, vertical) = (self.style.horizontal.opposite(), self.style.vertical.opposite());
        Self { angle: self.angle + HALF_TURN, style: TextStyle { horizontal, vertical, ..self.style }, ..self }
    }

    /// Covers what its mirror image left to right would cover, but can still be read.
    pub fn mirrored(self) -> Self {
        let style = TextStyle { vertical: self.style.vertical.opposite(), ..self.style };
        Self { angle: HALF_TURN - self.angle, style, ..self }
    }
}
