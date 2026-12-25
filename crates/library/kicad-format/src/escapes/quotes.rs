//! Texts in quotes.

/// The text as `OUTPUTFORMATTER::Quotes` writes it.
pub(crate) fn quoted(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for character in text.chars() {
        match character {
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\\' | '"' => quoted.extend(['\\', character]),
            _ => quoted.push(character),
        }
    }
    quoted.push('"');
    quoted
}

/// Resolves the backslashes of a text in quotes. KiCad keeps a backslash that begins no escape it knows.
pub(crate) fn without_backslashes(raw: &str) -> String {
    let mut bytes = Vec::with_capacity(raw.len());
    let mut rest = raw.as_bytes();
    while let [first, after @ ..] = rest {
        let (byte, length) = if *first == b'\\' { escaped(after) } else { (*first, 0) };
        bytes.push(byte);
        rest = &after[length..];
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The byte an escape stands for, and how many bytes it takes after the backslash.
fn escaped(after: &[u8]) -> (u8, usize) {
    match after.first() {
        Some(character @ (b'"' | b'\\')) => (*character, 1),
        Some(b'a') => (0x07, 1),
        Some(b'b') => (0x08, 1),
        Some(b'f') => (0x0c, 1),
        Some(b'n') => (b'\n', 1),
        Some(b'r') => (b'\r', 1),
        Some(b't') => (b'\t', 1),
        Some(b'v') => (0x0b, 1),
        Some(b'x') => match digits(&after[1..], 16, 2) {
            (_, 0) => (b'x', 1),
            (byte, length) => (byte, length + 1),
        },
        _ => match digits(after, 8, 3) {
            (_, 0) => (b'\\', 0),
            octal => octal,
        },
    }
}

/// The number that starts here, cut to one byte as in KiCad, and how many digits it has.
fn digits(text: &[u8], base: u32, at_most: usize) -> (u8, usize) {
    let digits = text.iter().take(at_most).map_while(|byte| char::from(*byte).to_digit(base));
    let (number, length) = digits.fold((0, 0), |(number, length), digit| (number * base + digit, length + 1));
    ((number & 0xff) as u8, length)
}
