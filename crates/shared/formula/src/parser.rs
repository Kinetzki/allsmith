use crate::{
    FormulaError, MAX_DEPTH, Problem,
    functions::{Function, constant, function, unit},
    tokens::{Kind, Token, tokens},
};

type Outcome<T = f64> = Result<T, FormulaError>;

/// What the formula gives. `number` knows the numbers of the project by their names.
pub fn value(formula: &str, number: &dyn Fn(&str) -> Option<f64>) -> Outcome {
    let tokens = tokens(formula)?;
    let mut parser = Parser { left: &tokens, end: formula.chars().count(), depth: 0, number };
    let value = parser.sum()?;
    match parser.left.first() {
        Some(token) => Err(unexpected(token)),
        // Without this, `-0` would be saved with its sign.
        None => Ok(value + 0.0),
    }
}

struct Parser<'a> {
    left: &'a [Token<'a>],
    end: usize,
    depth: usize,
    number: &'a dyn Fn(&str) -> Option<f64>,
}

impl Parser<'_> {
    fn sum(&mut self) -> Outcome {
        let mut value = self.product()?;
        while let Some((at, sign)) = self.sign(&['+', '-']) {
            let other = self.product()?;
            value = finite(at, if sign == '+' { value + other } else { value - other })?;
        }
        Ok(value)
    }

    fn product(&mut self) -> Outcome {
        let mut value = self.signed()?;
        while let Some((at, sign)) = self.sign(&['*', '/']) {
            let other = self.signed()?;
            value = if sign == '*' { finite(at, value * other)? } else { divided(at, value, other)? };
        }
        Ok(value)
    }

    fn signed(&mut self) -> Outcome {
        match self.sign(&['+', '-']) {
            Some((at, sign)) => {
                let value = self.deeper(at, Self::signed)?;
                Ok(if sign == '-' { -value } else { value })
            }
            None => self.power(),
        }
    }

    fn power(&mut self) -> Outcome {
        let base = self.with_unit()?;
        match self.sign(&['^']) {
            Some((at, _)) => {
                let exponent = self.deeper(at, Self::signed)?;
                finite(at, base.powf(exponent))
            }
            None => Ok(base),
        }
    }

    fn with_unit(&mut self) -> Outcome {
        if let [first, sign, second, name, rest @ ..] = self.left
            && let (Kind::Number(top), Kind::Sign('/'), Kind::Number(bottom), Kind::Name(name)) =
                (first.kind, sign.kind, second.kind, name.kind)
            && let Some(size) = unit(name)
        {
            // `1/2 in` is half an inch, as in every field for a length.
            self.left = rest;
            return finite(first.at, divided(sign.at, top, bottom)? * size);
        }
        let first = self.left.first().map(|token| token.kind);
        let value = self.primary()?;
        let takes_unit = matches!(first, Some(Kind::Number(_) | Kind::Sign('(')));
        let Some((Kind::Name(name), at)) = self.left.first().map(|token| (token.kind, token.at)) else {
            return Ok(value);
        };
        if !takes_unit {
            return Err(Problem::Unexpected(name.to_owned()).at(at));
        }
        let size = unit(name).ok_or_else(|| Problem::NoUnit(name.to_owned()).at(at))?;
        self.left = &self.left[1..];
        finite(at, value * size)
    }

    fn primary(&mut self) -> Outcome {
        let Some((token, rest)) = self.left.split_first() else { return Err(Problem::Unfinished.at(self.end)) };
        self.left = rest;
        match token.kind {
            Kind::Number(number) => finite(token.at, number),
            Kind::Sign('(') => {
                let value = self.deeper(token.at, Self::sum)?;
                self.close(token.at)?;
                Ok(value)
            }
            Kind::Name(name) => match self.sign(&['(']) {
                Some((open, _)) => self.call(token.at, name, open),
                None => constant(name)
                    .or_else(|| (self.number)(name))
                    .ok_or_else(|| Problem::UnknownNumber(name.to_owned()).at(token.at)),
            },
            Kind::Sign(_) => Err(unexpected(token)),
        }
    }

    fn call(&mut self, at: usize, name: &str, open: usize) -> Outcome {
        let function = function(name).ok_or_else(|| Problem::UnknownFunction(name.to_owned()).at(at))?;
        let mut value = self.deeper(open, Self::sum)?;
        match function {
            Function::One(work_out) => {
                if self.sign(&[',']).is_some() {
                    return Err(Problem::TakesOne(name.to_owned()).at(at));
                }
                value = work_out(value);
            }
            Function::Many(of_two) => {
                while self.sign(&[',']).is_some() {
                    value = of_two(value, self.deeper(open, Self::sum)?);
                }
            }
        }
        self.close(open)?;
        finite(at, value)
    }

    fn close(&mut self, open: usize) -> Outcome<()> {
        match self.left.first() {
            Some(token) if token.kind == Kind::Sign(')') => {
                self.left = &self.left[1..];
                Ok(())
            }
            Some(token) => Err(unexpected(token)),
            None => Err(Problem::Unclosed.at(open)),
        }
    }

    fn sign(&mut self, wanted: &[char]) -> Option<(usize, char)> {
        let (token, rest) = self.left.split_first()?;
        let Kind::Sign(sign) = token.kind else { return None };
        if !wanted.contains(&sign) {
            return None;
        }
        self.left = rest;
        Some((token.at, sign))
    }

    fn deeper(&mut self, at: usize, read: fn(&mut Self) -> Outcome) -> Outcome {
        if self.depth == MAX_DEPTH {
            return Err(Problem::TooDeep.at(at));
        }
        self.depth += 1;
        let value = read(self);
        self.depth -= 1;
        value
    }
}

fn divided(at: usize, top: f64, bottom: f64) -> Outcome {
    if bottom == 0.0 { Err(Problem::DivisionByZero.at(at)) } else { finite(at, top / bottom) }
}

fn finite(at: usize, value: f64) -> Outcome {
    if value.is_finite() { Ok(value) } else { Err(Problem::NoResult.at(at)) }
}

fn unexpected(token: &Token<'_>) -> FormulaError {
    let text = match token.kind {
        Kind::Number(number) => number.to_string(),
        Kind::Name(name) => name.to_owned(),
        Kind::Sign(sign) => sign.to_string(),
    };
    Problem::Unexpected(text).at(token.at)
}
