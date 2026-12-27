//! The functions that a file defines, written once for all that call them.

use std::collections::{BTreeMap, BTreeSet};

use crate::{
    order::in_order,
    outline::Outline,
    room::{NAME_BYTES, Room},
    spelling::{Speller, View},
    trouble::{Problem, Trouble},
    uses::{Place, Uses},
};

/// How many functions one may call, also through others.
const MAX_CALLS: usize = 100;

pub struct Body {
    pub text: String,
    /// The simulator puts the body where the function is called, so the caller needs these.
    pub uses: Uses,
}

pub struct Functions<'a> {
    room: &'a Room,
    bodies: BTreeMap<Place, Result<Body, Trouble>>,
}

impl<'a> Functions<'a> {
    pub fn of(outline: &Outline, room: &'a Room) -> Self {
        let called = |place: Place| {
            let calls = outline.function_at(place).body.calls();
            calls.into_iter().filter_map(|name| outline.function(place.0, name).ok().flatten()).collect()
        };
        let order = in_order(outline.function_places(), called);
        let mut functions = Self { room, bodies: BTreeMap::new() };
        for place in order.sorted {
            let body = match order.circles.get(&place) {
                Some(_) => Err(Problem::from("the function calls itself")),
                None => functions.write(outline, place),
            };
            let statement = outline.function_at(place).statement;
            functions.bodies.insert(place, body.map_err(|problem| problem.at(statement, place.0)));
        }
        functions
    }

    /// Those that it calls are there already.
    fn write(&self, outline: &Outline, place: Place) -> Result<Body, Problem> {
        let function = outline.function_at(place);
        let view = View { outline, functions: self, part: place.0 };
        let mut speller = Speller::of_function(view, &function.parameters);
        let body = speller.text(&function.body)?;
        let text = format!(".func {}({}) {{{body}}}", function.name, function.parameters.join(","));
        self.room.take(text.len())?;
        Ok(Body { text, uses: speller.uses })
    }

    /// The first of these names that a function uses for a value, itself or through others.
    pub fn first_used<'n>(&self, place: Place, names: &'n [String]) -> Result<Option<&'n str>, Problem> {
        let mut known = BTreeSet::from([place]);
        let mut waiting = vec![place];
        while let Some(place) = waiting.pop() {
            let uses = &self.body(place)?.uses;
            self.room.take((1 + uses.functions.len()) * NAME_BYTES)?;
            if let Some(name) = names.iter().find(|name| uses.values.has(name)) {
                return Ok(Some(name));
            }
            waiting.extend(uses.functions.iter().copied().filter(|place| known.insert(*place)));
            if known.len() > MAX_CALLS {
                return Err(format!("it calls more than {MAX_CALLS} functions").into());
            }
        }
        Ok(None)
    }

    pub fn body(&self, place: Place) -> Result<&Body, Problem> {
        match self.bodies.get(&place) {
            Some(Ok(body)) => Ok(body),
            Some(Err(trouble)) => Err(Problem::There(trouble.clone())),
            None => Err("the function calls itself".into()),
        }
    }
}
