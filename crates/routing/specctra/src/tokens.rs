use crate::BadResult;

/// Goes through nested lists in round brackets. However deep they are, a list that nobody looks into is only skipped.
pub struct Tokens<'a> {
    rest: &'a str,
}

enum Token<'a> {
    /// The beginning of a list.
    Open,
    Close,
    Word(&'a str),
}

impl<'a> Tokens<'a> {
    pub fn new(text: &'a str) -> Self {
        Self { rest: text }
    }

    /// Goes into the next list within this one and names it by its first word. None at the end of this one.
    pub fn next_list(&mut self) -> Result<Option<&'a str>, BadResult> {
        loop {
            match self.next()? {
                Token::Open => return self.word().map(Some),
                Token::Close => return Ok(None),
                Token::Word(_) => {}
            }
        }
    }

    /// None at the end of the list. Another list in place of a word is a mistake.
    pub fn next_word(&mut self) -> Result<Option<&'a str>, BadResult> {
        match self.next()? {
            Token::Open => Err(BadResult::Unreadable),
            Token::Close => Ok(None),
            Token::Word(word) => Ok(Some(word)),
        }
    }

    pub fn word(&mut self) -> Result<&'a str, BadResult> {
        self.next_word()?.ok_or(BadResult::Unreadable)
    }

    /// Leaves this list.
    pub fn leave(&mut self) -> Result<(), BadResult> {
        let mut depth = 1_usize;
        while depth > 0 {
            match self.next()? {
                Token::Open => depth += 1,
                Token::Close => depth -= 1,
                Token::Word(_) => {}
            }
        }
        Ok(())
    }

    pub fn is_at_end(&self) -> bool {
        self.rest.trim_ascii_start().is_empty()
    }

    fn next(&mut self) -> Result<Token<'a>, BadResult> {
        let rest = self.rest.trim_ascii_start();
        let (token, length) = match rest.bytes().next().ok_or(BadResult::CutOff)? {
            b'(' => (Token::Open, 1),
            b')' => (Token::Close, 1),
            b'"' => {
                let (word, _) = rest[1..].split_once('"').ok_or(BadResult::CutOff)?;
                (Token::Word(word), word.len() + 2)
            }
            _ => {
                let ends = |byte: u8| byte.is_ascii_whitespace() || matches!(byte, b'(' | b')');
                let length = rest.bytes().position(ends).ok_or(BadResult::CutOff)?;
                (Token::Word(&rest[..length]), length)
            }
        };
        self.rest = &rest[length..];
        Ok(token)
    }
}
