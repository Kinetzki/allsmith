//! Which places the objects of a Gerber file cover.

use gerber_parser::gerber_types::{MacroBoolean, MacroContent, MacroDecimal};

use crate::picture::{Form, Picture, Place, Stamp};

impl Picture {
    /// Compares places with whether something should be drawn there.
    pub fn check(&self, cases: &[(f64, f64, bool)]) {
        for (x, y, is_dark) in cases {
            assert_eq!(self.is_dark(*x, *y), *is_dark, "at {x}, {y}");
        }
    }

    /// Whether something is drawn here.
    pub fn is_dark(&self, x: f64, y: f64) -> bool {
        self.objects.iter().any(|object| match &object.form {
            Form::Flash { at, stamp } => stamp.covers([x - at[0], y - at[1]]),
            Form::Stroke { from, to, width } => distance_to_line([x, y], *from, *to) <= width / 2.0,
            Form::Region(border) => encloses(border, [x, y]),
        })
    }
}

impl Stamp {
    fn covers(&self, at: Place) -> bool {
        let [x, y] = at.map(f64::abs);
        match self {
            Self::Circle(diameter) => x.hypot(y) <= diameter / 2.0,
            Self::Rectangle([width, height]) => x <= width / 2.0 && y <= height / 2.0,
            Self::Obround([width, height]) => {
                let radius = width.min(*height) / 2.0;
                (x - (width / 2.0 - radius)).max(0.0).hypot((y - (height / 2.0 - radius)).max(0.0)) <= radius
            }
            Self::Parts(parts) => parts.iter().any(|part| part_covers(part, at)),
        }
    }
}

fn part_covers(part: &MacroContent, at: Place) -> bool {
    let number = |decimal: &MacroDecimal| match decimal {
        MacroDecimal::Value(value) => *value,
        other => panic!("{other:?} is not a number"),
    };
    let point = |(x, y): &(MacroDecimal, MacroDecimal)| [number(x), number(y)];
    match part {
        MacroContent::Circle(circle) => {
            assert_eq!((&circle.exposure, &circle.angle), (&MacroBoolean::Value(true), &None));
            let [x, y] = point(&circle.center);
            (at[0] - x).hypot(at[1] - y) <= number(&circle.diameter) / 2.0
        }
        MacroContent::VectorLine(line) => {
            assert_eq!((&line.exposure, number(&line.angle)), (&MacroBoolean::Value(true), 0.0));
            let (from, to) = (point(&line.start), point(&line.end));
            let along = [to[0] - from[0], to[1] - from[1]];
            let length = along[0].hypot(along[1]);
            let ahead = ((at[0] - from[0]) * along[0] + (at[1] - from[1]) * along[1]) / length;
            let aside = ((at[0] - from[0]) * along[1] - (at[1] - from[1]) * along[0]) / length;
            (0.0..=length).contains(&ahead) && aside.abs() <= number(&line.width) / 2.0
        }
        MacroContent::Outline(outline) => {
            assert_eq!((&outline.exposure, number(&outline.angle)), (&MacroBoolean::Value(true), 0.0));
            let mut border: Vec<_> = outline.points.iter().map(point).collect();
            assert_eq!(border.first(), border.last(), "an outline must be closed");
            border.pop();
            encloses(&border, at)
        }
        other => panic!("{other:?} is not expected"),
    }
}

fn distance_to_line(at: Place, from: Place, to: Place) -> f64 {
    let along = [to[0] - from[0], to[1] - from[1]];
    let square = along[0] * along[0] + along[1] * along[1];
    let ahead = (at[0] - from[0]) * along[0] + (at[1] - from[1]) * along[1];
    let part = if square > 0.0 { (ahead / square).clamp(0.0, 1.0) } else { 0.0 };
    (at[0] - from[0] - part * along[0]).hypot(at[1] - from[1] - part * along[1])
}

/// Counts how often a line to the right leaves the border, so a cut that is passed twice does not matter.
fn encloses(border: &[Place], at: Place) -> bool {
    let next = border.iter().cycle().skip(1);
    let crossings = border.iter().zip(next).filter(|([x1, y1], [x2, y2])| {
        (*y1 > at[1]) != (*y2 > at[1]) && at[0] < x1 + (at[1] - y1) / (y2 - y1) * (x2 - x1)
    });
    crossings.count() % 2 == 1
}
