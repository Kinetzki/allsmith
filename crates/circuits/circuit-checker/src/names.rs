use std::collections::HashMap;

use allsmith_electronics_state::CircuitState;

use crate::{drawing::End, pins::Pin};

/// A name of a net.
pub struct Name<'a> {
    pub text: &'a str,
    /// Where it stands first.
    pub end: End<'a>,
    /// Whether a supply symbol or a hidden supply pin has it.
    pub is_supply: bool,
    /// The index of its net, which may be called by another of its names.
    pub net: Option<usize>,
}

#[derive(Default)]
pub struct Names<'a> {
    pub all: Vec<Name<'a>>,
    by_text: HashMap<&'a str, usize>,
}

impl<'a> Names<'a> {
    pub fn new(state: &'a CircuitState, pins: &[Pin<'a>]) -> Self {
        let nets = state.netlist.nets();
        let meetings = state.netlist.meetings.iter();
        let called: HashMap<_, _> =
            meetings.map(|meeting| (meeting.names[1].as_str(), meeting.names[0].as_str())).collect();
        let net_of = |name: &'a str| {
            let name = called.get(name).copied().unwrap_or(name);
            nets.binary_search_by(|net| net.name.as_str().cmp(name)).ok()
        };
        let mut names = Self::default();
        let mut add = |text: &'a str, end: End<'a>, is_supply: bool| {
            let index = *names.by_text.entry(text).or_insert_with(|| {
                names.all.push(Name { text, end, is_supply, net: net_of(text) });
                names.all.len() - 1
            });
            names.all[index].is_supply |= is_supply;
        };
        for (index, pin) in pins.iter().enumerate() {
            if let Some(name) = pin.written_net() {
                add(name, End::Name(index), false);
            }
            if let Some(name) = pin.own_net() {
                add(name, End::Pin(index), true);
            }
        }
        for (page, sheet) in state.circuit.pages.iter().enumerate() {
            sheet.labels.iter().for_each(|label| add(label.net.as_str(), End::Label(page, label), false));
        }
        names
    }

    pub fn find(&self, text: &str) -> Option<&Name<'a>> {
        self.by_text.get(text).map(|index| &self.all[*index])
    }
}
