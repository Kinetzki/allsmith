//! Lines, shapes and texts of symbols.

use allsmith_electronics_model::{Length, Pin, Shape, SymbolDrawing, SymbolText};

use crate::{
    escapes,
    kinds::Kind,
    write::{
        list::Lists,
        shape::{USUAL_LINE, is_nearly_straight},
    },
};

/// KiCad's texts in symbols alone are turned in these.
const TENTHS: f64 = 10.0;

impl Lists {
    pub(super) fn symbol_items(&mut self, pins: &[Pin], drawings: &[SymbolDrawing], texts: &[SymbolText]) {
        drawings.iter().for_each(|drawing| self.symbol_drawing(drawing));
        texts.iter().for_each(|text| self.symbol_text(text));
        pins.iter().for_each(|pin| self.pin(pin));
    }

    fn symbol_drawing(&mut self, drawing: &SymbolDrawing) {
        match &drawing.shape {
            Shape::Lines { points } => self.drawn_with(drawing, "polyline", |lists| lists.points(points)),
            Shape::Polygon { points } => {
                let closed: Vec<_> = points.iter().chain(points.first()).copied().collect();
                self.drawn_with(drawing, "polyline", |lists| lists.points(&closed));
            }
            arc @ Shape::Arc { .. } if is_nearly_straight(arc) => {
                self.drawn_with(drawing, "polyline", |lists| lists.points(&arc.path()));
            }
            Shape::Arc { start, middle, end } => self.drawn_with(drawing, "arc", |lists| {
                lists.placed("start", *start);
                lists.placed("mid", *middle);
                lists.placed("end", *end);
            }),
            Shape::Circle { center, radius } => self.drawn_with(drawing, "circle", |lists| {
                lists.placed("center", *center);
                lists.measured("radius", *radius);
            }),
            Shape::Rectangle { from, to } => self.drawn_with(drawing, "rectangle", |lists| {
                lists.placed("start", *from);
                lists.placed("end", *to);
            }),
            Shape::Curve { points } => self.drawn_with(drawing, "bezier", |lists| lists.points(points)),
        }
    }

    fn drawn_with(&mut self, drawing: &SymbolDrawing, name: &'static str, places: impl FnOnce(&mut Self)) {
        // KiCad draws a line of its usual width for 0, and none for less.
        let width = if drawing.width > Length::ZERO { drawing.width } else { Length::from_nm(-self.step().nm()) };
        self.list(name, |lists| {
            places(lists);
            lists.stroke(width, USUAL_LINE);
            lists.list("fill", |lists| lists.list("type", |lists| lists.word(drawing.fill.word())));
        });
    }

    fn symbol_text(&mut self, text: &SymbolText) {
        // KiCad would make a field without a name of it.
        if text.place.hidden {
            self.leave_out("hidden texts of symbols");
            return;
        }
        let tenths = text.place.angle.degrees() * TENTHS;
        if (tenths - tenths.round()).abs() > 1e-3 {
            self.leave_out("angles finer than KiCad counts here");
        }
        self.list("text", |lists| {
            lists.text(&escapes::written(&text.text, &[]));
            lists.list("at", |lists| {
                lists.point(text.place.at);
                lists.count(tenths.round() as u32);
            });
            lists.page_effects(&text.place.style);
        });
    }
}
