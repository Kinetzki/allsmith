//! Replaces `${NAME}` in texts.

use std::cell::Cell;

use crate::escapes::{Stretch, stretches};

/// A variable can stand for a text with further ones. KiCad follows them about as far.
const MAX_DEPTH: usize = 10;
/// In one text.
const MAX_REPLACED: usize = 1_000;
/// Beyond this length nothing more is replaced. No name, value or field may be as long.
const MAX_BYTES: usize = 5_000;
/// In all texts of a schematic, whose sheets can use the same long text again and again.
const MAX_BYTES_IN_ALL: usize = 50_000_000;

pub(super) struct Expanded {
    pub text: String,
    /// Whether something was left as it was written, because nobody knows what it stands for.
    pub is_open: bool,
}

/// What has been made of all texts so far, in bytes.
#[derive(Default)]
pub(super) struct Expander {
    made: Cell<usize>,
}

struct Work<'w, 'v> {
    value_of: &'w dyn Fn(&str) -> Option<&'v str>,
    made: String,
    replaced: usize,
    is_open: bool,
}

impl Expander {
    pub fn expanded<'v>(&self, text: &str, value_of: &dyn Fn(&str) -> Option<&'v str>) -> Expanded {
        if !text.contains("${") && !text.contains("@{") {
            return Expanded { text: text.to_owned(), is_open: false };
        }
        let replaced = if self.made.get() < MAX_BYTES_IN_ALL { 0 } else { MAX_REPLACED };
        let mut work = Work { value_of, made: String::new(), replaced, is_open: false };
        work.write(text, 0);
        self.made.set(self.made.get() + work.made.len());
        Expanded { text: work.made, is_open: work.is_open }
    }
}

impl Work<'_, '_> {
    fn write(&mut self, text: &str, depth: usize) {
        for stretch in stretches(text) {
            match stretch {
                Stretch::Open(text) => self.write_open(text, depth),
                Stretch::Literal(text) => self.made.push_str(text),
            }
        }
    }

    fn write_open(&mut self, text: &str, depth: usize) {
        let mut rest = text;
        while let Some(start) = rest.find("${")
            && let Some(length) = rest[start..].find('}')
        {
            let end = start + length + 1;
            self.made.push_str(&rest[..start]);
            match (self.value_of)(&rest[start + 2..end - 1]) {
                Some(value) if self.can_go_on(depth) => {
                    self.replaced += 1;
                    self.write(value, depth + 1);
                }
                _ => {
                    self.is_open = true;
                    self.made.push_str(&rest[start..end]);
                }
            }
            rest = &rest[end..];
        }
        self.made.push_str(rest);
    }

    fn can_go_on(&self, depth: usize) -> bool {
        depth < MAX_DEPTH && self.replaced < MAX_REPLACED && self.made.len() < MAX_BYTES
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expanded(text: &str) -> (String, bool) {
        let value_of = |name: &str| match name {
            "BUS" => Some("I2C"),
            "SDA" => Some("${BUS}_SDA"),
            "SELF" => Some("${SELF}"),
            "EMPTY" => Some(""),
            "TREE" => Some("${TREE}${TREE}"),
            _ => None,
        };
        let Expanded { text, is_open } = Expander::default().expanded(text, &value_of);
        (text, is_open)
    }

    #[test]
    fn known_variables_are_replaced_and_others_stay() {
        let cases = [
            ("plain ~{RESET}", "plain ~{RESET}", false),
            ("${BUS}", "I2C", false),
            ("a ${SDA} b ${BUS}", "a I2C_SDA b I2C", false),
            ("${EMPTY}", "", false),
            ("${OTHER}/${BUS}", "${OTHER}/I2C", true),
            ("${BUS", "${BUS", false),
            ("${SELF}", "${SELF}", true),
            ("\\${BUS} is ${BUS}", "${BUS} is I2C", false),
            ("\\@{1 + 1}", "@{1 + 1}", false),
        ];
        for (text, made, is_open) in cases {
            assert_eq!(expanded(text), (made.to_owned(), is_open), "{text}");
        }
    }

    #[test]
    fn variables_that_multiply_come_to_an_end() {
        let (text, is_open) = expanded("${TREE}");
        assert!(is_open && text.len() < 20_000, "{}", text.len());
    }
}
