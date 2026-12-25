//! Texts in a box, which KiCad breaks into lines at their spaces.

use allsmith_electronics_model::{Angle, Bounds, Frame, Horizontal, Length, Point, TextStyle, Vertical};

use crate::{KicadError, measures::Editor, reader::List};

/// How far a text keeps away from its box, on the sides that someone reading it sees.
#[derive(Clone, Copy)]
pub(crate) struct Margins {
    pub left: Length,
    pub top: Length,
    pub right: Length,
    pub bottom: Length,
}

impl Margins {
    pub fn all(margin: Length) -> Self {
        Self { left: margin, top: margin, right: margin, bottom: margin }
    }

    /// Those of a box in which the text runs upwards, given as they lie on the page.
    pub fn turned(self) -> Self {
        Self { left: self.bottom, top: self.left, right: self.top, bottom: self.right }
    }
}

impl List<'_, '_> {
    pub fn margins(&mut self, editor: Editor) -> Result<Margins, KicadError> {
        let (left, top) = (self.length(editor)?, self.length(editor)?);
        let (right, bottom) = (self.length(editor)?, self.length(editor)?);
        Ok(Margins { left, top, right, bottom })
    }
}

/// The text with its line breaks, and where it stands. `corners` are those of the box, which is turned with the text.
pub(crate) fn lay_out(
    text: &str,
    corners: &[Point],
    angle: Angle,
    style: TextStyle,
    margins: Margins,
) -> Option<(String, Point)> {
    let upright = Frame::new(Point::ORIGIN, -angle);
    let bounds = Bounds::of(corners.iter().map(|corner| upright.point(*corner)))?;
    let room = bounds.width() - margins.left.nm() - margins.right.nm() - style.pen.nm();
    let x = match style.horizontal {
        Horizontal::Left => bounds.min.x + margins.left.nm(),
        Horizontal::Center => bounds.center().x,
        Horizontal::Right => bounds.max.x - margins.right.nm(),
    };
    let y = match style.vertical {
        Vertical::Top => bounds.max.y - margins.top.nm(),
        Vertical::Center => bounds.center().y,
        Vertical::Bottom => bounds.min.y + margins.bottom.nm(),
    };
    let at = Frame::new(Point::ORIGIN, angle).point(Point::nm(x, y));
    let lines: Vec<String> = text.split('\n').map(|line| broken(line, room, &style)).collect();
    Some((lines.join("\n"), at))
}

/// Follows `FONT::LinebreakText`, with its habit of measuring spaces only once the next word has come.
fn broken(line: &str, room: i64, style: &TextStyle) -> String {
    let space = measured(" ", style);
    let mut broken = String::with_capacity(line.len());
    let mut width = 0;
    let mut spaces = 0;
    let mut is_new_line = false;
    for word in words(line) {
        let letters = word.trim_end();
        let word_width = if letters.is_empty() { space } else { measured(letters, style) };
        if spaces > 0 && width + spaces * space + word_width > room {
            broken.push('\n');
            (width, spaces, is_new_line) = (0, 0, true);
        }
        if word == " " {
            spaces += 1;
            continue;
        }
        if !is_new_line {
            broken.extend(std::iter::repeat_n(' ', spaces as usize));
            width += spaces * space;
        }
        is_new_line = false;
        let unspaced = word.strip_suffix(' ');
        broken.push_str(unspaced.unwrap_or(word));
        spaces = i64::from(unspaced.is_some());
        width += word_width;
    }
    broken
}

/// The words with the space that follows each. Mark-up such as `~{two words}` is not split.
fn words(line: &str) -> Vec<&str> {
    let mut words = Vec::new();
    let (mut start, mut depth) = (0, 0);
    for (at, character) in line.char_indices() {
        match character {
            '{' if depth > 0 || line[..at].ends_with(['~', '^', '_']) => depth += 1,
            '}' if depth > 0 => depth -= 1,
            ' ' if depth == 0 => {
                words.push(&line[start..=at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    if start < line.len() {
        words.push(&line[start..]);
    }
    words
}

/// How far the pen moves on while writing this. The letters themselves end a little before or behind that place, but
/// a bar written behind them shows it.
fn measured(text: &str, style: &TextStyle) -> i64 {
    let style = TextStyle { horizontal: Horizontal::Left, ..*style };
    let reach = |text: &str| Bounds::around(&style.patches(text)).map_or(0, |bounds| bounds.max.x);
    reach(&format!("{text}|")) - reach("|")
}
