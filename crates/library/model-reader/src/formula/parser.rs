//! Reads formulas in the spellings of PSpice, LTspice and ngspice.

use std::mem;

use super::{Formula, Level, Operator};
use crate::{names, number::Number, words::Words};

/// How far brackets and the like may go into one another.
const MAX_DEPTH: usize = 100;

/// The longer ones first.
const OPERATORS: [(&str, Operator); 16] = [
    ("||", Operator::Or),
    ("|", Operator::Or),
    ("&&", Operator::And),
    ("&", Operator::And),
    ("==", Operator::Equal),
    ("!=", Operator::Unequal),
    ("<=", Operator::LessOrEqual),
    ("<", Operator::Less),
    (">=", Operator::GreaterOrEqual),
    (">", Operator::Greater),
    ("**", Operator::Power),
    ("^", Operator::Power),
    ("*", Operator::Times),
    ("/", Operator::Over),
    ("+", Operator::Plus),
    ("-", Operator::Minus),
];

pub struct Parser<'w, 'a> {
    words: &'w mut Words<'a>,
    depth: usize,
    is_enclosed: bool,
    /// Whether this is the right side of a comparison.
    is_compared: bool,
}

impl<'w, 'a> Parser<'w, 'a> {
    pub fn new(words: &'w mut Words<'a>) -> Self {
        Self { words, depth: 0, is_enclosed: false, is_compared: false }
    }

    /// `a ? b : c` counts as the function `if`.
    pub fn formula(&mut self) -> Result<Formula, String> {
        self.deeper(|parser| {
            let condition = parser.operands(Level::Anything)?;
            if !parser.words.eat('?') {
                return Ok(condition);
            }
            let yes = parser.formula()?;
            parser.words.expect(':')?;
            let no = parser.formula()?;
            Ok(Formula::Call("if".to_owned(), vec![condition, yes, no]))
        })
    }

    pub fn enclosed(&mut self) -> Result<Formula, String> {
        let opening = self.words.rest().chars().next().filter(|sign| "({'\"".contains(*sign));
        let opening = opening.ok_or("a formula in braces is missing")?;
        self.words.skip(1);
        let formula = self.inside()?;
        match opening {
            '(' | '{' => self.closing()?,
            quote => self.words.expect(quote)?,
        }
        Ok(formula)
    }

    /// In files of makers a bracket can close a brace, and a brace a bracket. Within a formula both mean the same.
    fn closing(&mut self) -> Result<(), String> {
        let is_closed = self.words.eat(')') || self.words.eat('}');
        if is_closed { Ok(()) } else { Err("a closing bracket is missing".to_owned()) }
    }

    /// Within brackets of any kind.
    fn inside(&mut self) -> Result<Formula, String> {
        let was_enclosed = mem::replace(&mut self.is_enclosed, true);
        let was_compared = mem::take(&mut self.is_compared);
        let formula = self.formula()?;
        (self.is_enclosed, self.is_compared) = (was_enclosed, was_compared);
        Ok(formula)
    }

    fn deeper<T>(&mut self, read: impl FnOnce(&mut Self) -> Result<T, String>) -> Result<T, String> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err("its brackets go too deep into one another".to_owned());
        }
        let found = read(self)?;
        self.depth -= 1;
        Ok(found)
    }

    /// Operands with everything between them that binds tighter than `looser`.
    fn operands(&mut self, looser: Level) -> Result<Formula, String> {
        self.deeper(|parser| {
            let is_denied = parser.words.rest().starts_with(['!', '~']);
            let mut left = parser.operand()?;
            let mut last = Level::Anything;
            while let Some((operator, length)) = parser.operator(&left) {
                let level = operator.level();
                if level <= looser {
                    break;
                }
                // PSpice does not say how it reads `!a<b`, `a<b<c` and `a^b^c`.
                let is_unclear = level == last && matches!(level, Level::Comparison | Level::Power);
                if is_unclear || is_denied && level >= Level::Comparison {
                    return Err("it can be read in two ways, because brackets are missing".to_owned());
                }
                parser.words.skip(length);
                let right = parser.right_side(level)?;
                let operator = match operator {
                    Operator::Either if left.is_condition() && right.is_condition() => Operator::Unequal,
                    Operator::Either => return Err("`^` stands between a condition and a number".to_owned()),
                    operator => operator,
                };
                left = left.followed_by(operator, right);
                last = level;
            }
            Ok(left)
        })
    }

    fn operator(&self, left: &Formula) -> Option<(Operator, usize)> {
        let rest = self.words.rest();
        let (text, operator) = OPERATORS.into_iter().find(|(text, _)| rest.starts_with(text))?;
        let is_either = text == "^" && (left.is_condition() || self.is_compared && compares(&rest[1..]));
        Some((if is_either { Operator::Either } else { operator }, text.len()))
    }

    fn right_side(&mut self, level: Level) -> Result<Formula, String> {
        match level {
            Level::Power if self.words.eat('-') => Ok(Formula::Negative(Box::new(self.single()?))),
            Level::Power => self.single(),
            Level::Comparison => {
                let was_compared = mem::replace(&mut self.is_compared, true);
                let right = self.operands(level)?;
                self.is_compared = was_compared;
                Ok(right)
            }
            _ => self.operands(level),
        }
    }

    /// A sign goes before the whole power: `-x**2` is negative.
    fn operand(&mut self) -> Result<Formula, String> {
        if self.words.eat('+') {
            self.operands(Level::Sign)
        } else if self.words.eat('-') {
            Ok(Formula::Negative(Box::new(self.operands(Level::Sign)?)))
        } else if self.words.eat('!') || self.words.eat('~') {
            Ok(Formula::Not(Box::new(self.operands(Level::Sign)?)))
        } else {
            self.single()
        }
    }

    fn single(&mut self) -> Result<Formula, String> {
        match self.words.rest().chars().next() {
            Some('(' | '{' | '\'' | '"') => self.enclosed(),
            Some(sign) if sign.is_ascii_digit() || sign == '.' => self.number(),
            Some(sign) if sign.is_ascii_alphabetic() || sign == '_' => self.named(),
            Some(sign) => Err(format!("`{sign}` is not understood")),
            None => Err("it ends too early".to_owned()),
        }
    }

    /// PSpice also reads `0 .5` in a formula as one number (A351).
    fn number(&mut self) -> Result<Formula, String> {
        let rest = self.words.rest();
        let whole = &rest[..rest.find(|sign: char| !sign.is_ascii_digit()).unwrap_or(rest.len())];
        let behind = rest[whole.len()..].trim_start();
        let has_gap = whole.len() + behind.len() < rest.len();
        let is_split = has_gap && !whole.is_empty() && behind.starts_with('.');
        if self.is_enclosed && is_split && behind[1..].starts_with(|sign: char| sign.is_ascii_digit()) {
            let (_, length) = Number::at_start(behind)?;
            let (number, _) = Number::at_start(&format!("{whole}{}", &behind[..length]))?;
            self.words.skip(rest.len() - behind.len() + length);
            return Ok(Formula::Number(number));
        }
        let (number, length) = Number::at_start(rest)?;
        self.words.skip(length);
        Ok(Formula::Number(number))
    }

    fn named(&mut self) -> Result<Formula, String> {
        let name = names::identifier(self.words.identifier())?;
        if !self.words.eat('(') {
            return Ok(Formula::Name(name.to_owned()));
        }
        if name.eq_ignore_ascii_case("v") {
            let net = names::checked(self.words.word())?.to_owned();
            let other = if self.words.eat(',') { Some(names::checked(self.words.word())?.to_owned()) } else { None };
            self.words.expect(')')?;
            return Ok(Formula::Voltage(net, other));
        }
        if name.eq_ignore_ascii_case("i") {
            let element = names::checked(self.words.word())?.to_owned();
            self.words.expect(')')?;
            return Ok(Formula::Current(element));
        }
        let mut arguments = Vec::new();
        if !self.words.eat(')') {
            arguments.push(self.inside()?);
            while self.words.eat(',') {
                arguments.push(self.inside()?);
            }
            self.closing()?;
        }
        Ok(Formula::Call(name.to_owned(), arguments))
    }
}

/// Whether a comparison follows before the condition ends. Then `^` before it stands between two conditions, as in
/// `a>1 ^ b>1`.
fn compares(text: &str) -> bool {
    let mut depth = 0;
    for (at, sign) in text.char_indices() {
        match sign {
            '(' | '{' => depth += 1,
            ')' | '}' if depth == 0 => return false,
            ')' | '}' => depth -= 1,
            '<' | '>' if depth == 0 => return true,
            '=' | '!' if depth == 0 => return text[at..].starts_with("==") || text[at..].starts_with("!="),
            '&' | '|' | '^' | ',' | '?' | ':' if depth == 0 => return false,
            _ => {}
        }
    }
    false
}
