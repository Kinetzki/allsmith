use allsmith_lettering::Font;

/// Text gets no smaller than this part of its intended height to make it fit.
const SMALLEST: f64 = 0.6;
const ELLIPSIS: char = '…';

/// Joins the lines of a text and drops control characters, which have no picture of their own.
pub fn one_line(text: &str) -> String {
    let is_break = |c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}');
    text.split(is_break).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ").trim().to_owned()
}

/// Shrinks a line to fit `width`, and shortens it if that is not enough.
/// Returns the text and its height.
pub fn fit(text: &str, height: f64, width: f64, font: &Font) -> (String, f64) {
    let text = one_line(text);
    let natural = font.width(&text, height);
    if natural <= width {
        return (text, height);
    }
    let height = height * (width / natural).max(SMALLEST);
    (shorten(text, height, width, font), height)
}

/// Breaks text into at most `max_lines` lines no wider than `width`.
pub fn wrap(text: &str, height: f64, width: f64, max_lines: usize, font: &Font) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in one_line(text).split_whitespace() {
        let longer = lines.last().map(|line| format!("{line} {word}"));
        match (longer, lines.last_mut()) {
            (Some(longer), Some(line)) if font.width(&longer, height) <= width => *line = longer,
            _ => lines.push(word.to_owned()),
        }
    }
    if lines.len() > max_lines {
        lines.truncate(max_lines);
        if let Some(line) = lines.last_mut() {
            line.push(ELLIPSIS);
        }
    }
    lines.into_iter().map(|line| shorten(line, height, width, font)).collect()
}

fn shorten(mut text: String, height: f64, width: f64, font: &Font) -> String {
    if font.width(&text, height) <= width + 1e-9 {
        return text;
    }
    while !text.is_empty() && font.width(&format!("{text}{ELLIPSIS}"), height) > width {
        text.pop();
    }
    text.push(ELLIPSIS);
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_becomes_one_line_without_control_characters() {
        for (text, expected) in [
            ("Bracket", "Bracket"),
            ("two\r\nlines", "two lines"),
            ("  a\n\n\tb\u{0}c\u{7f}\u{85}d\u{2028}e ", "a b c d e"),
            ("\n", ""),
            (r"C:\n (x) 100% ^J", r"C:\n (x) 100% ^J"),
        ] {
            assert_eq!(one_line(text), expected, "{text:?}");
        }
    }

    #[test]
    fn a_long_text_shrinks_before_it_is_cut() {
        let font = Font::embedded().unwrap();
        let text = "Mounting bracket";
        let natural = font.width(text, 5.0);
        assert_eq!(fit(text, 5.0, natural + 0.1, &font), (text.to_owned(), 5.0));

        let (fitted, height) = fit(text, 5.0, natural * 0.8, &font);
        assert_eq!(fitted, text);
        assert!((height - 4.0).abs() < 1e-9, "{height}");

        let (fitted, height) = fit(text, 5.0, natural * 0.3, &font);
        assert!((height - 3.0).abs() < 1e-9, "{height}");
        assert!(fitted.starts_with("Mount") && fitted.ends_with('…'), "{fitted}");
        assert!(font.width(&fitted, height) <= natural * 0.3);
    }

    #[test]
    fn wrapped_lines_stay_within_the_width() {
        let font = Font::embedded().unwrap();
        let text = "the section plane does not cut the model";
        let lines = wrap(text, 2.5, 30.0, 6, &font);
        assert_eq!(lines.join(" "), text);
        assert!(lines.len() > 1 && lines.iter().all(|line| font.width(line, 2.5) <= 30.0), "{lines:?}");

        let cut = wrap(&"word ".repeat(100), 2.5, 30.0, 3, &font);
        assert_eq!(cut.len(), 3);
        assert!(cut[2].ends_with('…'), "{cut:?}");
        let unbroken = wrap(&"w".repeat(500), 2.5, 30.0, 3, &font);
        assert!(font.width(&unbroken[0], 2.5) <= 30.0, "{unbroken:?}");
    }
}
