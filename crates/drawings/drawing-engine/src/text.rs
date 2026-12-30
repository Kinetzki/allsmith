//! What a dimension says: rows from top to bottom, and in each of them pieces from left to right.

use allsmith_doc_model::DimensionTolerance;
use allsmith_sheet_model::TextPiece;

use crate::number::Unit;

#[derive(Debug, Default)]
pub struct Row(pub Vec<TextPiece>);

impl Row {
    pub fn of(text: &str) -> Self {
        Self(vec![TextPiece::Plain { text: text.to_owned() }])
    }

    /// Goes on with the last piece. Behind two numbers above each other it begins a new one.
    pub fn text(&mut self, more: &str) {
        match self.0.last_mut() {
            Some(TextPiece::Plain { text }) => text.push_str(more),
            _ if more.is_empty() => {}
            _ => self.0.push(TextPiece::Plain { text: more.trim_start().to_owned() }),
        }
    }

    /// A size behind its sign, followed by its tolerance.
    pub fn size(&mut self, sign: &str, value: f64, unit: Unit, tolerance: Option<DimensionTolerance>) {
        let Some(tolerance) = tolerance else {
            return self.text(&format!("{sign}{}", unit.format(value)));
        };
        self.text(&format!("{sign}{}", unit.format_exact(value)));
        match tolerance {
            DimensionTolerance::Both { value } => self.text(&format!(" ±{}", unit.format_exact(value))),
            DimensionTolerance::Limits { upper, lower } => self.limits([upper, lower], unit),
            DimensionTolerance::Fit { code } => {
                self.text(&format!(" {}", code.code()));
                if let Some(limits) = code.deviations(value) {
                    self.text(" (");
                    self.limits(limits, unit);
                    self.text(")");
                }
            }
        }
    }

    fn limits(&mut self, limits: [f64; 2], unit: Unit) {
        let [upper, lower] = unit.format_limits(limits);
        self.0.push(TextPiece::Stacked { upper, lower });
    }
}

/// All rows in one line, for lists and for agents.
pub fn in_one_line(rows: &[Row]) -> String {
    let mut line = String::new();
    for piece in rows.iter().flat_map(|row| &row.0) {
        let next = match piece {
            TextPiece::Plain { text } => text.clone(),
            TextPiece::Stacked { upper, lower } => format!("{upper}/{lower}"),
        };
        if !(line.is_empty() || line.ends_with('(') || next.starts_with(')')) {
            line.push(' ');
        }
        line.push_str(&next);
    }
    line
}
