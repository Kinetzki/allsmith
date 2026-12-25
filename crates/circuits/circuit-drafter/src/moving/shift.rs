use allsmith_electronics_model::{Angle, Frame, Label, PageText, Point, Supply, Turn, UnitPlace};

use crate::touch::Line;

/// Where things go: turned counterclockwise around a point, then mirrored left to right at the vertical line through
/// it, then moved.
#[derive(Debug, Clone, Copy)]
pub struct Shift {
    around: Point,
    by: Point,
    turn: Turn,
    mirrored: bool,
}

impl Shift {
    pub fn new(around: Point, by: Point, turn: Turn, mirrored: bool) -> Self {
        Self { around, by, turn, mirrored }
    }

    /// What brings a symbol from one place to the other.
    pub fn between(old: &UnitPlace, new: &UnitPlace) -> Self {
        // A mirrored symbol turns the other way.
        let turn = if old.mirrored { old.turn + back(new.turn) } else { new.turn + back(old.turn) };
        Self { around: old.at, by: new.at - old.at, turn, mirrored: old.mirrored != new.mirrored }
    }

    /// How far everything moves, if it keeps its direction.
    pub fn plain(&self) -> Option<Point> {
        (self.turn == Turn::None && !self.mirrored).then_some(self.by)
    }

    pub fn is_nothing(&self) -> bool {
        self.plain() == Some(Point::ORIGIN)
    }

    pub fn point(&self, point: Point) -> Point {
        Frame::on_page(self.around + self.by, self.turn, self.mirrored).point(point - self.around)
    }

    pub fn line(&self, line: &Line) -> Line {
        Line { from: self.point(line.from), to: self.point(line.to) }
    }

    pub fn unit(&self, place: &UnitPlace) -> UnitPlace {
        let (turn, mirrored) = self.stand(place.turn, place.mirrored);
        UnitPlace { at: self.point(place.at), turn, mirrored, ..*place }
    }

    pub fn supply(&self, supply: &Supply) -> Supply {
        let (turn, mirrored) = self.stand(supply.turn, supply.mirrored);
        Supply { at: self.point(supply.at), turn, mirrored, ..supply.clone() }
    }

    pub fn label(&self, label: &Label) -> Label {
        let turn = label.turn + self.turn;
        let turn = if self.mirrored { back(turn) + Turn::Half } else { turn };
        Label { at: self.point(label.at), turn, ..label.clone() }
    }

    /// It fills the same place as if it were turned and mirrored itself, but it can still be read.
    pub fn text(&self, text: &PageText) -> PageText {
        let mut place = text.place;
        place.at = self.point(place.at);
        if self.plain().is_none() {
            place.angle = place.angle + self.turn.into();
            if self.mirrored {
                place.angle = Angle::from_degrees(180) - place.angle;
                place.style.vertical = place.style.vertical.opposite();
            }
            if place.angle.is_on_its_head() {
                place = place.turned_around();
            }
        }
        PageText { place, ..text.clone() }
    }

    fn stand(&self, turn: Turn, mirrored: bool) -> (Turn, bool) {
        let by = if mirrored { back(self.turn) } else { self.turn };
        (turn + by, mirrored != self.mirrored)
    }
}

/// The turn that takes this one back.
fn back(turn: Turn) -> Turn {
    match turn {
        Turn::Quarter => Turn::ThreeQuarters,
        Turn::ThreeQuarters => Turn::Quarter,
        turn => turn,
    }
}
