//! Formulas of a file, by what they mean and not by how they are spelled.

mod parser;

use self::parser::Parser;
use crate::{number::Number, words::Words};

#[derive(Debug, Clone, PartialEq)]
pub enum Formula {
    Number(Number),
    Name(String),
    /// Of a net, against another one if that is named.
    Voltage(String, Option<String>),
    /// Through an element.
    Current(String),
    Call(String, Vec<Formula>),
    Negative(Box<Formula>),
    Not(Box<Formula>),
    /// Operands that bind equally tight, from left to right. There is always more than the first.
    Chain(Box<Formula>, Vec<(Operator, Formula)>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operator {
    Or,
    /// One of two conditions, but not both.
    Either,
    And,
    Equal,
    Unequal,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
    Plus,
    Minus,
    Times,
    Over,
    Power,
}

/// How tight something binds, beginning with the loosest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Anything,
    Or,
    Either,
    And,
    Comparison,
    Sum,
    Product,
    Sign,
    Power,
    Single,
    /// Tighter than anything, for operands that are always put in brackets.
    Enclosed,
}

impl Operator {
    pub fn level(self) -> Level {
        match self {
            Self::Or => Level::Or,
            Self::Either => Level::Either,
            Self::And => Level::And,
            Self::Equal | Self::Unequal | Self::Less | Self::LessOrEqual | Self::Greater | Self::GreaterOrEqual => {
                Level::Comparison
            }
            Self::Plus | Self::Minus => Level::Sum,
            Self::Times | Self::Over => Level::Product,
            Self::Power => Level::Power,
        }
    }
}

impl Formula {
    /// As far as the formula goes.
    pub fn read(words: &mut Words) -> Result<Self, String> {
        Parser::new(words).formula()
    }

    /// One in braces, brackets or quotes.
    pub fn read_enclosed(words: &mut Words) -> Result<Self, String> {
        Parser::new(words).enclosed()
    }

    pub fn from_number(word: &str) -> Result<Self, String> {
        let digits = word.strip_prefix(['+', '-']).unwrap_or(word);
        let (number, length) = Number::at_start(digits)?;
        if length < digits.len() {
            return Err(format!("`{word}` is not a number"));
        }
        let number = Self::Number(number);
        Ok(if word.starts_with('-') { Self::Negative(Box::new(number)) } else { number })
    }

    pub fn as_number(&self) -> Option<f64> {
        match self {
            Self::Number(number) => Some(number.value()),
            Self::Negative(inner) => match &**inner {
                Self::Number(number) => Some(-number.value()),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn level(&self) -> Level {
        match self {
            Self::Number(_) | Self::Name(_) | Self::Voltage(..) | Self::Current(_) | Self::Call(..) => Level::Single,
            Self::Negative(_) => Level::Sign,
            // The simulator binds it tighter, others do not.
            Self::Not(_) => Level::And,
            Self::Chain(_, rest) => rest.first().map_or(Level::Single, |(operator, _)| operator.level()),
        }
    }

    /// Whether it is true or false.
    fn is_condition(&self) -> bool {
        self.level() <= Level::Comparison
    }

    /// The functions that are called, also within one another.
    pub fn calls(&self) -> Vec<&str> {
        let mut calls = Vec::new();
        self.collect_calls(&mut calls);
        calls
    }

    fn collect_calls<'a>(&'a self, calls: &mut Vec<&'a str>) {
        match self {
            Self::Number(_) | Self::Name(_) | Self::Voltage(..) | Self::Current(_) => {}
            Self::Call(name, arguments) => {
                calls.push(name);
                arguments.iter().for_each(|argument| argument.collect_calls(calls));
            }
            Self::Negative(inner) | Self::Not(inner) => inner.collect_calls(calls),
            Self::Chain(first, rest) => {
                first.collect_calls(calls);
                rest.iter().for_each(|(_, operand)| operand.collect_calls(calls));
            }
        }
    }

    /// `a+b` and then `-c` become `a+b-c`, so that long sums do not nest.
    fn followed_by(self, operator: Operator, right: Self) -> Self {
        let level = operator.level();
        let goes_on = self.level() == level && !matches!(level, Level::Comparison | Level::Power);
        match self {
            Self::Chain(first, mut rest) if goes_on => {
                rest.push((operator, right));
                Self::Chain(first, rest)
            }
            left => Self::Chain(Box::new(left), vec![(operator, right)]),
        }
    }
}
