//! Takes a statement apart from left to right.

use crate::{formula::Formula, names};

#[derive(Debug, Clone)]
pub struct Words<'a> {
    /// Never begins with a blank.
    rest: &'a str,
}

impl<'a> Words<'a> {
    pub fn new(statement: &'a str) -> Self {
        Self { rest: statement.trim_start() }
    }

    /// What has not been read yet.
    pub fn rest(&self) -> &'a str {
        self.rest
    }

    pub fn is_empty(&self) -> bool {
        self.rest.is_empty()
    }

    pub fn skip(&mut self, bytes: usize) {
        self.rest = self.rest[bytes..].trim_start();
    }

    pub fn eat(&mut self, sign: char) -> bool {
        let is_next = self.rest.starts_with(sign);
        if is_next {
            self.skip(sign.len_utf8());
        }
        is_next
    }

    pub fn expect(&mut self, sign: char) -> Result<(), String> {
        if self.eat(sign) { Ok(()) } else { Err(format!("`{sign}` is missing")) }
    }

    /// Commas and round brackets, which say nothing between nets and between values.
    pub fn skip_marks(&mut self) {
        let is_mark = |sign: char| sign.is_whitespace() || ",()".contains(sign);
        self.rest = self.rest.trim_start_matches(is_mark);
    }

    /// Empty where no word is next.
    pub fn next_word(&self) -> &'a str {
        let ends = |sign: char| sign.is_whitespace() || ",(){}='\"".contains(sign);
        &self.rest[..self.rest.find(ends).unwrap_or(self.rest.len())]
    }

    pub fn word(&mut self) -> &'a str {
        let word = self.next_word();
        self.skip(word.len());
        word
    }

    pub fn eat_word(&mut self, word: &str) -> bool {
        let is_next = self.next_word().eq_ignore_ascii_case(word);
        if is_next {
            self.skip(word.len());
        }
        is_next
    }

    /// `PARAMS:`, also when the first name stands right behind it.
    pub fn eat_params(&mut self) -> bool {
        const PARAMS: &str = "params:";
        let is_next = self.rest.get(..PARAMS.len()).is_some_and(|word| word.eq_ignore_ascii_case(PARAMS));
        if is_next {
            self.skip(PARAMS.len());
        }
        is_next
    }

    /// A text in quotes, and these with it. None where none begins, or where it does not end.
    pub fn quoted(&mut self) -> Option<&'a str> {
        let quote = self.rest.chars().next().filter(|sign| ['\'', '"'].contains(sign))?;
        let text = &self.rest[..self.rest[1..].find(quote)? + 2];
        self.skip(text.len());
        Some(text)
    }

    /// Letters, digits and `_`.
    pub fn identifier(&mut self) -> &'a str {
        let ends = |sign: char| !sign.is_ascii_alphanumeric() && sign != '_';
        let identifier = &self.rest[..self.rest.find(ends).unwrap_or(self.rest.len())];
        self.skip(identifier.len());
        identifier
    }

    /// Whether the next word is a name that something is assigned to.
    pub fn is_at_assignment(&self) -> bool {
        self.rest[self.next_word().len()..].trim_start().starts_with('=')
    }

    /// Whether a number or a formula is next, and not a name.
    pub fn is_at_value(&self) -> bool {
        self.rest.starts_with(|sign: char| sign.is_ascii_digit() || "+-.{'\"".contains(sign))
    }

    /// One value on its own: a number, a name, or a formula in braces or quotes. `1 -2` are two of them.
    pub fn value(&mut self) -> Result<Formula, String> {
        for sign in ['-', '+'] {
            if self.rest.starts_with(sign) && self.rest[1..].starts_with('{') {
                self.skip(1);
                let value = Formula::read_enclosed(self)?;
                return Ok(if sign == '-' { Formula::Negative(Box::new(value)) } else { value });
            }
        }
        if self.rest.starts_with(['{', '\'', '"']) {
            return Formula::read_enclosed(self);
        }
        if self.is_at_value() {
            return Formula::from_number(self.word());
        }
        match self.word() {
            "" => Err("a value is missing".to_owned()),
            name => Ok(Formula::Name(names::identifier(name)?.to_owned())),
        }
    }

    /// `a=1 b={2*c}` up to the end, also spelled `a 1 b {2*c}` (A351).
    pub fn assignments(&mut self) -> Result<Vec<(&'a str, Formula)>, String> {
        let mut assignments = Vec::new();
        loop {
            while self.eat(',') {}
            if self.is_empty() {
                return Ok(assignments);
            }
            let name = names::identifier(self.word())?;
            self.eat('=');
            assignments.push((name, Formula::read(self)?));
        }
    }

    pub fn finish(&self) -> Result<(), String> {
        if self.is_empty() { Ok(()) } else { Err(format!("`{}` is not understood", self.rest)) }
    }
}
