//! Writes the brackets of KiCad's files, the counterpart of `reader`.

use allsmith_electronics_model::{Angle, Length, Point, Ratio, Size};

use super::{grid::Grid, number};
use crate::{escapes::quoted, left_out::LeftOuts};

/// Before this column, KiCad puts one point after the other on a line.
const POINTS_END: usize = 99;
/// From this column on, the next word of a list begins a new line.
const WORDS_END: usize = 72;
/// KiCad's texts end at the first of these.
const NUL: char = '\0';

/// A file in the layout that `KICAD_FORMAT::Prettify` gives it. What belongs into a list is written by a function, so
/// that every bracket is closed, and whatever comes from a document goes out in quotes.
pub(super) struct Lists {
    /// How messages call the file.
    file: String,
    text: String,
    depth: usize,
    /// Counted in bytes, as KiCad does it.
    column: usize,
    /// Whether the list that was opened last is a point.
    is_at_point: bool,
    /// Whether a line was broken between two words since the last bracket that stands alone.
    is_broken: bool,
    /// Whether this is an entry of a library table, which stays on its line.
    is_in_entry: bool,
    grid: Grid,
    left_out: LeftOuts,
}

impl Lists {
    /// One list with everything in it.
    pub fn write(file: &str, name: &'static str, grid: Grid, contents: impl FnOnce(&mut Self)) -> (String, LeftOuts) {
        let mut lists = Self {
            file: file.to_owned(),
            text: String::new(),
            depth: 0,
            column: 0,
            is_at_point: false,
            is_broken: false,
            is_in_entry: false,
            grid,
            left_out: LeftOuts::default(),
        };
        lists.list(name, contents);
        lists.text.push('\n');
        (lists.text, lists.left_out)
    }

    pub fn list(&mut self, name: &'static str, contents: impl FnOnce(&mut Self)) {
        self.open(name);
        contents(self);
        self.close();
    }

    /// For the lists that KiCad calls by a number.
    pub fn numbered(&mut self, number: u32, contents: impl FnOnce(&mut Self)) {
        self.open(&number.to_string());
        contents(self);
        self.close();
    }

    /// A list that stays on one line with everything in it.
    pub fn entry(&mut self, name: &'static str, contents: impl FnOnce(&mut Self)) {
        self.open(name);
        self.is_in_entry = true;
        contents(self);
        self.push(")");
        self.depth -= 1;
        self.is_in_entry = false;
    }

    /// For contents whose places are counted from somewhere else.
    pub fn within(&mut self, grid: Grid, contents: impl FnOnce(&mut Self)) {
        let outside = std::mem::replace(&mut self.grid, grid);
        contents(self);
        self.grid = outside;
    }

    /// For copies of something whose losses are listed elsewhere.
    pub fn quietly(&mut self, contents: impl FnOnce(&mut Self)) {
        let listed = std::mem::take(&mut self.left_out);
        contents(self);
        self.left_out = listed;
    }

    pub fn leave_out(&mut self, what: &str) {
        self.left_out.add_unwritten(what, &self.file);
    }

    /// One of KiCad's own words.
    pub fn word(&mut self, word: &'static str) {
        self.next_word(word);
    }

    /// Any text at all, which is read again as it is given here.
    pub fn text(&mut self, text: &str) {
        if text.contains(NUL) {
            self.leave_out("characters that KiCad has not");
            self.next_word(&quoted(&text.replace(NUL, "")));
        } else {
            self.next_word(&quoted(text));
        }
    }

    pub fn count(&mut self, count: u32) {
        self.next_word(&count.to_string());
    }

    pub fn length(&mut self, length: Length) {
        let rounded = self.grid.length(length);
        if rounded != length {
            self.leave_out("lengths finer than KiCad counts here");
        }
        self.next_word(&number::decimal(rounded.nm()));
    }

    pub fn point(&mut self, point: Point) {
        let (place, is_exact) = self.grid.place(point);
        if !is_exact {
            self.leave_out("places finer than KiCad counts here");
        }
        self.next_word(&number::decimal(place.x));
        self.next_word(&number::decimal(place.y));
    }

    pub fn size(&mut self, size: Size) {
        self.length(size.width);
        self.length(size.height);
    }

    /// How fine lengths can be here.
    pub fn step(&self) -> Length {
        self.grid.step()
    }

    pub fn angle(&mut self, angle: Angle) {
        self.next_word(&number::general(angle.degrees()));
    }

    /// The same for the few that KiCad gives a sign, so that none is above half a turn.
    pub fn signed_angle(&mut self, angle: Angle) {
        let degrees = angle.degrees();
        self.next_word(&number::general(if degrees > 180.0 { degrees - 360.0 } else { degrees }));
    }

    pub fn ratio(&mut self, ratio: Ratio) {
        self.next_word(&number::fraction(f64::from(ratio)));
    }

    pub fn fraction(&mut self, value: f64) {
        self.next_word(&number::fraction(value));
    }

    pub fn flag(&mut self, name: &'static str, is_set: bool) {
        self.list(name, |lists| lists.word(if is_set { "yes" } else { "no" }));
    }

    pub fn named(&mut self, name: &'static str, text: &str) {
        self.list(name, |lists| lists.text(text));
    }

    pub fn measured(&mut self, name: &'static str, length: Length) {
        self.list(name, |lists| lists.length(length));
    }

    pub fn placed(&mut self, name: &'static str, point: Point) {
        self.list(name, |lists| lists.point(point));
    }

    pub fn id(&mut self, id: &str) {
        self.named("uuid", id);
    }

    /// `(pts (xy 0 0) (xy 1 0) ...)`
    pub fn points(&mut self, points: &[Point]) {
        self.list("pts", |lists| points.iter().for_each(|point| lists.placed("xy", *point)));
    }

    fn open(&mut self, name: &str) {
        let is_point = name == "xy";
        if self.text.is_empty() {
            self.push("(");
        } else if self.is_in_entry || (self.is_at_point && is_point && self.column < POINTS_END) {
            self.push(" (");
        } else {
            self.begin_line();
            self.push("(");
        }
        self.is_at_point = is_point;
        self.depth += 1;
        self.push(name);
    }

    fn close(&mut self) {
        self.depth -= 1;
        // A text ends with its quote, so this can only be a bracket.
        if !self.is_in_entry && (self.text.ends_with(')') || self.is_broken) {
            self.begin_line();
            self.is_broken = false;
        }
        self.push(")");
    }

    fn next_word(&mut self, word: &str) {
        if self.is_at_point || self.is_in_entry || self.column < WORDS_END {
            self.push(" ");
        } else {
            self.begin_line();
            self.is_broken = true;
        }
        self.push(word);
    }

    fn begin_line(&mut self) {
        self.text.push('\n');
        self.text.extend(std::iter::repeat_n('\t', self.depth));
        self.column = self.depth;
    }

    fn push(&mut self, text: &str) {
        self.text.push_str(text);
        self.column += text.len();
    }
}
