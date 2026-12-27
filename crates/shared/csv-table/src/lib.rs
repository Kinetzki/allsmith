//! Tables as RFC 4180 describes them, with nothing in them that a spreadsheet would run.

pub fn row(cells: &[String]) -> String {
    cells.join(",") + "\r\n"
}

/// A cell in quotes. One that a spreadsheet would run as a formula gets an apostrophe in front (A157).
pub fn text(content: &str) -> String {
    // Spreadsheets skip what cannot be seen in front of a formula, and some know its wide signs.
    let first = content.chars().find(|letter| !letter.is_whitespace() && !letter.is_control());
    let is_formula = matches!(first, Some('=' | '+' | '-' | '@' | '\u{FF1D}' | '\u{FF0B}' | '\u{FF0D}' | '\u{FF20}'));
    format!("\"{}{}\"", if is_formula { "'" } else { "" }, content.replace('"', "\"\""))
}

#[cfg(test)]
mod tests {
    use super::{row, text};

    #[test]
    fn a_text_stays_a_text_in_a_spreadsheet() {
        for (content, cell) in [
            ("OUT", "\"OUT\""),
            ("", "\"\""),
            ("a \"b\", c", "\"a \"\"b\"\", c\""),
            ("=1+1", "\"'=1+1\""),
            (" \t@SUM(A1)", "\"' \t@SUM(A1)\""),
            ("\u{FF1D}1", "\"'\u{FF1D}1\""),
            ("V(=1)", "\"V(=1)\""),
        ] {
            assert_eq!(text(content), cell);
        }
        assert_eq!(row(&[text("R1"), "4.7".into()]), "\"R1\",4.7\r\n");
    }
}
