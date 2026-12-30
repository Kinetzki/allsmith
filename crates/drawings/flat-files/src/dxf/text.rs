use std::fmt::Write;

/// Writes any text as one line of ASCII that readers show literally.
///
/// Everything outside printable ASCII becomes `\U+XXXX`, in UTF-16 units as AutoCAD expects. A
/// line break therefore cannot end the value and start a group code of its own. Characters that
/// would introduce an escape are escaped themselves.
pub fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    let mut units = [0; 2];
    let mut previous = None;
    for character in text.chars() {
        match character {
            // A lone caret introduces a control character, and one before a space is a caret.
            '^' => escaped.push_str("^ "),
            // `%%d` and its like stand for special signs. There is no escape for them that all
            // readers know, so an invisible space keeps the two characters apart.
            '%' if previous == Some('%') => escaped.push_str("\\U+200B%"),
            '\\' => push_unit(&mut escaped, u16::from(b'\\')),
            ' '..='~' => escaped.push(character),
            _ => character.encode_utf16(&mut units).iter().for_each(|unit| push_unit(&mut escaped, *unit)),
        }
        previous = Some(character);
    }
    escaped
}

fn push_unit(escaped: &mut String, unit: u16) {
    // Writing to a string cannot fail.
    let _ = write!(escaped, "\\U+{unit:04X}");
}

#[cfg(test)]
mod tests {
    use super::escape;

    #[test]
    fn t_drawexp_02_escapes_leave_nothing_that_a_reader_would_interpret() {
        for (text, escaped) in [
            ("Plate (left)", "Plate (left)"),
            ("⌀8 45°", r"\U+23008 45\U+00B0"),
            ("Größe", r"Gr\U+00F6\U+00DFe"),
            ("😀", r"\U+D83D\U+DE00"),
            (r"C:\U+0041", r"C:\U+005CU+0041"),
            ("a\r\n0\nLINE", r"a\U+000D\U+000A0\U+000ALINE"),
            ("x^2^J", "x^ 2^ J"),
            ("100%", "100%"),
            ("5%%d", r"5%\U+200B%d"),
            ("%%%", r"%\U+200B%\U+200B%"),
            ("\u{7f}\u{85}\0", r"\U+007F\U+0085\U+0000"),
        ] {
            assert_eq!(escape(text), escaped, "{text:?}");
        }
    }
}
