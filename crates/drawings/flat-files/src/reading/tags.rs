//! A DXF file is a list of tags: a group code on one line and its value on the next.

use super::NotRead;

/// Beyond this many units, sums and products would no longer be exact, and nobody draws there.
const FARTHEST: f64 = 1e12;

#[derive(Debug, Clone, Copy)]
pub struct Tag<'a> {
    pub code: i32,
    /// In whatever encoding the file has. Everything that matters here is ASCII.
    pub value: &'a [u8],
    /// Of the value, counted from 1.
    pub line: usize,
}

impl Tag<'_> {
    pub fn is(&self, code: i32, value: &str) -> bool {
        self.code == code && self.value.eq_ignore_ascii_case(value.as_bytes())
    }

    pub fn number(&self) -> Result<f64, NotRead> {
        let refused = |why| Err(NotRead::not_dxf(format!("line {}: {} {why}", self.line, shown(self.value))));
        match parsed::<f64>(self.value) {
            Some(number) if number.is_nan() || number.is_infinite() => refused("is not a number"),
            Some(number) if number.abs() > FARTHEST => refused("is too large"),
            Some(number) => Ok(number),
            None => refused("is not a number"),
        }
    }

    /// 0 for anything else.
    pub fn integer(&self) -> i64 {
        parsed(self.value).unwrap_or(0)
    }
}

pub struct Tags<'a> {
    rest: Option<&'a [u8]>,
    line: usize,
    line_end: u8,
}

impl<'a> Tags<'a> {
    pub fn of(bytes: &'a [u8]) -> Self {
        const BYTE_ORDER_MARK: &[u8] = b"\xEF\xBB\xBF";
        let text = bytes.strip_prefix(BYTE_ORDER_MARK).unwrap_or(bytes);
        let line_end = if text.contains(&b'\n') { b'\n' } else { b'\r' };
        Self { rest: Some(text), line: 0, line_end }
    }

    fn line(&mut self) -> Option<&'a [u8]> {
        let rest = self.rest?;
        let (line, rest) = match rest.iter().position(|byte| *byte == self.line_end) {
            Some(end) => (&rest[..end], Some(&rest[end + 1..])),
            None => (rest, None),
        };
        self.rest = rest;
        self.line += 1;
        Some(line.trim_ascii())
    }

    /// The file must not end here.
    pub fn next(&mut self) -> Result<Tag<'a>, NotRead> {
        let ends_early = || NotRead::not_dxf("it ends in the middle");
        let code = self.line().ok_or_else(ends_early)?;
        let code_line = self.line;
        let value = self.line().ok_or_else(ends_early)?;
        let code = parsed(code).ok_or_else(|| {
            let is_cut_off = self.rest.is_none() && code.is_empty();
            if is_cut_off { ends_early() } else { NotRead::not_dxf(format!("line {code_line} has no group code")) }
        })?;
        Ok(Tag { code, value, line: self.line })
    }
}

fn parsed<T: std::str::FromStr>(value: &[u8]) -> Option<T> {
    std::str::from_utf8(value).ok()?.parse().ok()
}

/// The beginning of a value, for messages.
fn shown(value: &[u8]) -> String {
    const MOST: usize = 30;
    let text: String = String::from_utf8_lossy(value).chars().filter(|letter| !letter.is_control()).collect();
    let is_long = text.chars().count() > MOST;
    format!("\"{}{}\"", text.chars().take(MOST).collect::<String>(), if is_long { "…" } else { "" })
}
