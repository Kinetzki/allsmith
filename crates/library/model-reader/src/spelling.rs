//! Writes formulas so that the simulator calculates what they mean in the file.

use crate::{
    bodies::Functions,
    formula::{Formula, Level, Operator},
    functions, names,
    outline::Outline,
    trouble::Problem,
    uses::Uses,
};

const MAX_CHARS: usize = 100_000;

/// Up to here `exp` is calculated as it is, and above as a straight line (A351). The simulator's own `exp` becomes one
/// from 14 on, but only in formulas that may use nets.
const EXP_LIMIT: &str = "80";
const E: &str = "2.718281828459045";

/// Farther out than any table goes.
const FAR: f64 = 1e30;

/// Where names are looked up.
#[derive(Clone, Copy)]
pub struct View<'a> {
    pub outline: &'a Outline<'a>,
    pub functions: &'a Functions<'a>,
    pub part: usize,
}

impl View<'_> {
    /// `GND` is 0 V where it is no pin (A435).
    pub fn net<'n>(&self, name: &'n str) -> &'n str {
        let is_pin = self.outline.parts[self.part].nets.has(name);
        if names::is_ground(name) && !is_pin { "0" } else { name }
    }
}

pub struct Speller<'a> {
    view: View<'a>,
    /// Of the function whose body this is.
    parameters: Option<&'a [String]>,
    may_use_nets: bool,
    pub uses: Uses,
}

impl<'a> Speller<'a> {
    /// For what has to be known before the simulation begins.
    pub fn of_values(view: View<'a>) -> Self {
        Self { view, parameters: None, may_use_nets: false, uses: Uses::default() }
    }

    /// For what follows the nets.
    pub fn of_nets(view: View<'a>) -> Self {
        Self { may_use_nets: true, ..Self::of_values(view) }
    }

    /// For the body of a function, which can be called from both.
    pub fn of_function(view: View<'a>, parameters: &'a [String]) -> Self {
        Self { parameters: Some(parameters), ..Self::of_nets(view) }
    }

    /// As it stands on a line: a number, or a formula in braces.
    pub fn value(&mut self, formula: &Formula) -> Result<String, Problem> {
        let text = self.text(formula)?;
        Ok(if formula.as_number().is_some() { text } else { format!("{{{text}}}") })
    }

    pub fn text(&mut self, formula: &Formula) -> Result<String, Problem> {
        let text = match formula {
            Formula::Number(number) => number.text().to_owned(),
            Formula::Name(name) => self.name(name)?,
            Formula::Voltage(net, other) => {
                self.use_nets()?;
                let net = self.net(net)?;
                match other {
                    Some(other) => format!("V({net},{})", self.net(other)?),
                    None => format!("V({net})"),
                }
            }
            Formula::Current(element) => {
                self.use_nets()?;
                let element = names::unmistakable(element);
                self.uses.currents.insert(names::key(&element));
                format!("I({element})")
            }
            Formula::Call(name, arguments) => self.call(name, arguments)?,
            Formula::Negative(inner) => format!("-{}", self.operand(inner, Level::Power)?),
            Formula::Not(inner) => format!("!({})", self.text(inner)?),
            Formula::Chain(first, rest) => self.chain(first, rest)?,
        };
        if text.len() > MAX_CHARS { Err("its formula becomes too long".into()) } else { Ok(text) }
    }

    fn chain(&mut self, first: &Formula, rest: &[(Operator, Formula)]) -> Result<String, Problem> {
        let mut text = String::new();
        for (operator, operand) in rest {
            // The simulator misreads some comparisons and conditions without brackets.
            let (left, right) = match operator {
                Operator::Or | Operator::Either | Operator::And | Operator::Equal | Operator::Unequal => {
                    (Level::Enclosed, Level::Enclosed)
                }
                Operator::Less | Operator::LessOrEqual | Operator::Greater | Operator::GreaterOrEqual => {
                    (Level::Sum, Level::Sum)
                }
                Operator::Plus | Operator::Minus => (Level::Sum, Level::Product),
                Operator::Times | Operator::Over => (Level::Product, Level::Sign),
                Operator::Power => (Level::Single, Level::Single),
            };
            if text.is_empty() {
                text = self.operand(first, left)?;
            }
            let operand = self.operand(operand, right)?;
            let operand = if operand.starts_with('-') { format!("({operand})") } else { operand };
            text = text + spelled(*operator) + &operand;
        }
        Ok(text)
    }

    fn operand(&mut self, formula: &Formula, level: Level) -> Result<String, Problem> {
        let text = self.text(formula)?;
        self.enclosed(formula, text, level)
    }

    /// The text of the formula, in brackets when it binds looser than `level`.
    fn enclosed(&self, formula: &Formula, text: String, level: Level) -> Result<String, Problem> {
        Ok(if self.level(formula)? < level { format!("({text})") } else { text })
    }

    /// How tight the text binds, where one call can become a product.
    fn level(&self, formula: &Formula) -> Result<Level, Problem> {
        let is_product = match formula {
            Formula::Call(name, _) if self.view.outline.function(self.view.part, name)?.is_none() => {
                match names::key(name).as_str() {
                    "pwrs" => true,
                    "exp" => self.may_use_nets,
                    _ => false,
                }
            }
            _ => false,
        };
        Ok(if is_product { Level::Product } else { formula.level() })
    }

    fn use_nets(&mut self) -> Result<(), Problem> {
        self.uses.needs_nets = true;
        if self.may_use_nets { Ok(()) } else { Err("nets and the time cannot be used in this value".into()) }
    }

    fn net(&mut self, net: &str) -> Result<String, Problem> {
        let name = self.uses.nets.on_line(self.view.net(net))?;
        let Some(parameters) = self.parameters else { return Ok(name) };
        // Whether it is a pin depends on the part that calls the function.
        if names::is_ground(net) {
            return Err(format!("a function that uses the net {net} is not supported").into());
        }
        // The simulator would put the argument there.
        if parameters.contains(&names::key(&name)) {
            return Err(format!("the function is called with a net for {net}, which is not supported").into());
        }
        Ok(name)
    }

    fn name(&mut self, name: &str) -> Result<String, Problem> {
        let own = names::own(name);
        if self.parameters.is_some_and(|parameters| parameters.contains(&names::key(&own))) {
            return Ok(own);
        }
        let place = self.view.outline.value(self.view.part, &own)?;
        if place.is_none() {
            match names::key(name).as_str() {
                "e" => return Ok(E.to_owned()),
                "pi" => return Ok("3.141592653589793".to_owned()),
                "temp" | "temper" => return Ok("temp".to_owned()),
                constant @ ("vt" | "gmin") => return Ok(constant.to_owned()),
                quantity @ ("time" | "hertz") => {
                    self.use_nets()?;
                    return Ok(quantity.to_owned());
                }
                _ => {}
            }
        }
        self.uses.values.insert(own.clone(), place);
        Ok(own)
    }

    fn call(&mut self, name: &str, arguments: &[Formula]) -> Result<String, Problem> {
        let own = self.view.outline.function(self.view.part, name)?;
        let known = functions::known(&names::key(name));
        let (count, needs_nets) = match (own, known) {
            (Some(place), _) => {
                let count = self.view.outline.function_at(place).parameters.len();
                (count..=count, self.view.functions.body(place)?.uses.needs_nets)
            }
            (None, Some(known)) => (known.arguments, known.needs_nets),
            (None, None) => return Err(format!("the function {name} is not supported").into()),
        };
        if !count.contains(&arguments.len()) {
            return Err(format!("the function {name} is called with {} values", arguments.len()).into());
        }
        if needs_nets {
            self.use_nets()?;
        }
        if let Some(place) = own {
            // The simulator puts the inner function into the outer one first, and then the values of the outer one.
            if self.uses.functions.insert(place)
                && let Some(parameters) = self.parameters
                && let Some(parameter) = self.view.functions.first_used(place, parameters)?
            {
                return Err(format!("{parameter} has another meaning in the function {name}").into());
            }
            return Ok(format!("{}({})", names::own(name), self.arguments(arguments)?));
        }
        let first = arguments.first().ok_or("a function is called without a value")?;
        let name = names::key(name);
        if self.may_use_nets
            && ["log", "ln"].contains(&&*name)
            && let Some(text) = self.logarithm_of_exp(first)?
        {
            return Ok(text);
        }
        Ok(match &*name {
            "arctan" => format!("atan({})", self.text(first)?),
            "exp" if self.may_use_nets => {
                let whole = self.text(first)?;
                let operand = self.enclosed(first, whole.clone(), Level::Sum)?;
                format!("pow({E},min({whole},{EXP_LIMIT}))*(1+max({operand}-{EXP_LIMIT},0))")
            }
            // The simulator's own ones have the wrong sign for negative numbers.
            "pwr" => format!("pow(abs({}),{})", self.text(first)?, self.arguments(&arguments[1..])?),
            "pwrs" => {
                let base = self.text(first)?;
                format!("sgn({base})*pow(abs({base}),{})", self.arguments(&arguments[1..])?)
            }
            "pwl" => self.line(first, &arguments[1..])?,
            "table" => self.table(first, &arguments[1..])?,
            name => format!("{name}({})", self.arguments(arguments)?),
        })
    }

    /// Transistors conduct like `log(c+exp(x))`, with an x far above the limit of `exp`. There it is written as
    /// `x+log(1+c*exp(-x))`, which is the same (A455).
    fn logarithm_of_exp(&mut self, sum: &Formula) -> Result<Option<String>, Problem> {
        let Formula::Chain(first, rest) = sum else { return Ok(None) };
        let [(Operator::Plus, second)] = &rest[..] else { return Ok(None) };
        let (number, exponent) = match (&**first, second) {
            (number @ (Formula::Number(_) | Formula::Name(_)), Formula::Call(name, exponent))
            | (Formula::Call(name, exponent), number @ (Formula::Number(_) | Formula::Name(_)))
                if names::key(name) == "exp" && self.view.outline.function(self.view.part, name)?.is_none() =>
            {
                (number, exponent)
            }
            _ => return Ok(None),
        };
        let [exponent] = &exponent[..] else { return Ok(None) };
        let (number, whole) = (self.text(number)?, self.text(exponent)?);
        let summand = self.enclosed(exponent, whole.clone(), Level::Sum)?;
        let negated = self.enclosed(exponent, whole.clone(), Level::Power)?;
        Ok(Some(format!(
            "if({summand}>0,{summand}+log(1+{number}*pow({E},-{negated})),log({number}+pow({E},{whole})))"
        )))
    }

    fn arguments(&mut self, arguments: &[Formula]) -> Result<String, Problem> {
        let texts: Result<Vec<_>, _> = arguments.iter().map(|argument| self.text(argument)).collect();
        Ok(texts?.join(","))
    }

    /// `TABLE` keeps its first and last value outside, but the simulator's own function goes on in a straight line. So it
    /// gets one more point on either side. These also let it notice when points with names fall. Otherwise it would
    /// calculate nonsense without a word.
    pub fn table(&mut self, input: &Formula, points: &[Formula]) -> Result<String, Problem> {
        if points.is_empty() || !points.len().is_multiple_of(2) || !points.iter().all(is_plain) {
            return Err("the points of a table have to be pairs of numbers or names".into());
        }
        check_rising(points)?;
        let [first, last] = [&points[1], &points[points.len() - 1]].map(|value| self.text(value));
        if points.len() == 2 {
            return first;
        }
        let (input, points) = (self.text(input)?, self.arguments(points)?);
        Ok(format!("pwl({input},-{FAR:e},{},{points},{FAR:e},{})", first?, last?))
    }

    /// The simulator's own function, which goes on outside its points. With names it has to be a table that was read
    /// before.
    fn line(&mut self, input: &Formula, points: &[Formula]) -> Result<String, Problem> {
        let is_far = |point: &Formula, end| point.as_number() == Some(end);
        let is_table = matches!(points, [first, .., last, _] if is_far(first, -FAR) && is_far(last, FAR));
        let is_usable = |point: &Formula| if is_table { is_plain(point) } else { point.as_number().is_some() };
        if !points.len().is_multiple_of(2) || !points.iter().all(is_usable) {
            return Err("the points of pwl have to be pairs of numbers".into());
        }
        check_rising(points)?;
        Ok(format!("pwl({},{})", self.text(input)?, self.arguments(points)?))
    }
}

/// Whether it is a number or a name.
fn is_plain(point: &Formula) -> bool {
    match point {
        Formula::Negative(inner) => matches!(**inner, Formula::Number(_) | Formula::Name(_)),
        point => matches!(point, Formula::Number(_) | Formula::Name(_)),
    }
}

fn check_rising(points: &[Formula]) -> Result<(), Problem> {
    let inputs = points.iter().step_by(2).filter_map(Formula::as_number);
    if inputs.is_sorted() { Ok(()) } else { Err("the points of the table do not rise".into()) }
}

fn spelled(operator: Operator) -> &'static str {
    match operator {
        Operator::Or => "||",
        Operator::Either | Operator::Unequal => "!=",
        Operator::And => "&&",
        Operator::Equal => "==",
        Operator::Less => "<",
        Operator::LessOrEqual => "<=",
        Operator::Greater => ">",
        Operator::GreaterOrEqual => ">=",
        Operator::Plus => "+",
        Operator::Minus => "-",
        Operator::Times => "*",
        Operator::Over => "/",
        Operator::Power => "**",
    }
}
