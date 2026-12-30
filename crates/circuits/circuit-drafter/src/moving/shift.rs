use allsmith_electronics_model::{Angle, Frame, Label, Point, Supply, TextPlace, Turn, UnitPlace};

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

    pub fn none() -> Self {
        Self::new(Point::ORIGIN, Point::ORIGIN, Turn::None, false)
    }

    /// The same, but moved on from there.
    pub fn then(self, by: Point) -> Self {
        Self { by: self.by + by, ..self }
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
    pub fn text(&self, place: TextPlace) -> TextPlace {
        let moved = TextPlace { at: self.point(place.at), ..place };
        if self.plain().is_some() {
            return moved;
        }
        let turned = TextPlace { angle: moved.angle + Angle::from(self.turn), ..moved };
        if self.mirrored { turned.mirrored().upright() } else { turned.upright() }
    }

    /// The same for a text of a symbol that stays where it is. Both places are as seen from the symbol.
    pub fn caption(&self, own: TextPlace, unit: &UnitPlace) -> TextPlace {
        let symbol = unit.frame();
        self.text(own.on_page(&symbol, unit.turn)).off_page(&symbol, unit.turn)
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
