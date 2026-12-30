//! Writes names of nets at pins and takes them away.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use allsmith_doc_model::DocError;
use allsmith_electronics_model::{CircuitEdit, Component, Length, NetName, PageId, Pin, PinUse, Symbol, UnitPlace};

use super::Draft;
use crate::{
    DraftError, Parts, PinName,
    error::{invalid, renamed},
    pins::{WIRES, in_front_of, named, stacked, unit_of},
    touch::{Line, Thing, What},
};

/// A pin of a component, together with those that lie on top of it.
struct Stack {
    component: Arc<Component>,
    symbol: Arc<Symbol>,
    /// Of the pin itself.
    number: String,
    /// Of all of them.
    numbers: BTreeSet<String>,
}

impl Stack {
    fn new(component: &Arc<Component>, symbol: &Arc<Symbol>, number: &str) -> Self {
        Self {
            component: Arc::clone(component),
            symbol: Arc::clone(symbol),
            number: number.to_owned(),
            numbers: stacked(symbol, number),
        }
    }

    fn pins(&self) -> impl Iterator<Item = &Pin> {
        self.symbol.pins().filter(|pin| pin.number == self.number)
    }

    /// What is written at the pins, by their numbers.
    fn uses(&self) -> impl Iterator<Item = (&String, &PinUse)> {
        self.numbers.iter().filter_map(|number| self.component.pins.get_key_value(number))
    }

    fn is(&self, what: What) -> bool {
        let What::Pin { component, unit, pin } = what else { return false };
        let pin = unit_of(&self.symbol, unit).and_then(|unit| unit.pins.get(pin));
        component == self.component.id && pin.is_some_and(|pin| self.numbers.contains(&pin.number))
    }

    /// Lines of this length in front of the pin, wherever it stands. It can be in several units.
    fn wires(&self, length: Length) -> Vec<(&UnitPlace, Line, &Pin)> {
        let units = self.component.units.iter();
        let wires = units.flat_map(|place| {
            let pins = unit_of(&self.symbol, place.unit).into_iter().flat_map(|unit| &unit.pins);
            pins.filter(|pin| pin.number == self.number).map(move |pin| {
                let frame = place.frame();
                let line = Line { from: frame.point(pin.at), to: frame.point(in_front_of(pin, length.nm())) };
                (place, line, pin)
            })
        });
        wires.collect()
    }
}

impl<P: Parts> Draft<'_, P> {
    pub(super) fn connect(
        &mut self,
        path: &str,
        name: &PinName,
        net_path: &str,
        net: &NetName,
    ) -> Result<(), DraftError<P::Error>> {
        let stack = self.find(path, name)?;
        self.connect_stack(path, &name.0, &stack, net_path, net)
    }

    /// Connects a pin that nobody has named. An error calls it as `called` says.
    pub(super) fn connect_pin(
        &mut self,
        path: &str,
        pin: What,
        called: &str,
        net: &NetName,
    ) -> Result<(), DraftError<P::Error>> {
        self.stack_at(pin)?.map_or(Ok(()), |stack| self.connect_stack(path, called, &stack, path, net))
    }

    fn connect_stack(
        &mut self,
        path: &str,
        called: &str,
        stack: &Stack,
        net_path: &str,
        net: &NetName,
    ) -> Result<(), DraftError<P::Error>> {
        if !stack.pins().any(Pin::connects) {
            return Err(invalid(path, format!("{called} is a pin that must stay unconnected")).into());
        }
        let is_right = |usage: &PinUse| matches!(usage, PinUse::Net { net: written, .. } if written == net);
        let wrong: Vec<_> = stack.uses().filter(|(_, usage)| !is_right(usage)).collect();
        let is_on_net =
            stack.uses().any(|(_, usage)| is_right(usage)) || (wrong.is_empty() && self.is_drawn_on(stack, net));
        let mut pins: BTreeMap<_, _> = wrong.into_iter().map(|(number, _)| (number.clone(), None)).collect();
        if !is_on_net {
            self.write_down(net_path, net)?;
            pins.insert(stack.number.clone(), Some(self.written(path, called, stack, net)?));
        }
        self.set_pins(net_path, stack, pins)?;
        self.nets.name(stack.component.id, &stack.number, net);
        Ok(())
    }

    pub(super) fn disconnect(&mut self, path: &str, name: &PinName) -> Result<(), DraftError<P::Error>> {
        let stack = self.find(path, name)?;
        let mut uses = stack.uses().map(|(_, usage)| usage).peekable();
        let is_left_open = uses.peek().is_some() && uses.all(|usage| *usage == PinUse::Unused);
        if !is_left_open {
            self.refuse_held(path, name, &stack)?;
        }
        let pins = stack.uses().map(|(number, _)| (number.clone(), None)).collect();
        Ok(self.set_pins(path, &stack, pins)?)
    }

    pub(super) fn leave_open(&mut self, path: &str, name: &PinName) -> Result<(), DraftError<P::Error>> {
        let stack = self.find(path, name)?;
        self.refuse_held(path, name, &stack)?;
        let others = stack.numbers.iter().filter(|it| stack.component.pins.get(*it) != Some(&PinUse::Unused));
        let pins = others.map(|number| (number.clone(), Some(PinUse::Unused))).collect();
        Ok(self.set_pins(path, &stack, pins)?)
    }

    /// Changes a name wherever it stands. That of a net that nobody has named stands nowhere, so it is written down
    /// first.
    pub(super) fn rename_net(
        &mut self,
        path: &str,
        from: &NetName,
        to: &NetName,
        joins: bool,
    ) -> Result<(), DraftError<P::Error>> {
        if from == to {
            return Ok(());
        }
        if self.nets.unnamed(to).is_some() {
            if !joins {
                return Err(DocError::NetsWouldJoin { names: [from.to_string(), to.to_string()] }.into());
            }
            self.write_down(&format!("{path}.to"), to)?;
        }
        self.write_down(&format!("{path}.from"), from)?;
        let edit = CircuitEdit::RenameNet { from: from.clone(), to: to.clone(), joins };
        self.edit(edit).map_err(|error| renamed(error, |field| format!("{path}.{field}")))?;
        self.nets.rename(from, to);
        Ok(())
    }

    fn find(&self, path: &str, name: &PinName) -> Result<Stack, DraftError<P::Error>> {
        let PinName(name) = name;
        let Some((component, wanted)) = name.split_once('.') else {
            return Err(invalid(path, "must be a reference and a pin, such as U1.3").into());
        };
        let component = self.component(component)?;
        let symbol = self.copies.catalog().symbol(component.symbol)?;
        let pins = named(symbol, wanted);
        let pin = pins.iter().find(|pin| !pin.hidden).or(pins.first());
        let pin = pin.ok_or_else(|| DocError::NotFound { what: "pin", id: name.clone() })?;
        let stack = Stack::new(component, symbol, &pin.number);
        if pins.iter().all(|pin| stack.numbers.contains(&pin.number)) {
            return Ok(stack);
        }
        let mut seen = BTreeSet::new();
        let numbers = pins.iter().map(|pin| &pin.number).filter(|number| seen.insert(*number));
        Err(DraftError::AmbiguousPin { pin: name.clone(), numbers: numbers.cloned().collect() })
    }

    /// None for what is no pin.
    fn stack_at(&self, what: What) -> Result<Option<Stack>, DocError> {
        let What::Pin { component, unit, pin } = what else { return Ok(None) };
        let Some(component) = self.editor.component(component) else { return Ok(None) };
        let symbol = self.copies.catalog().symbol(component.symbol)?;
        let pin = unit_of(symbol, unit).and_then(|unit| unit.pins.get(pin));
        Ok(pin.map(|pin| Stack::new(component, symbol, &pin.number)))
    }

    /// Whether the pin belongs to the net without having its name.
    fn is_drawn_on(&self, stack: &Stack, net: &NetName) -> bool {
        stack.pins().any(|pin| pin.supply_net() == Some(net.as_str()))
            || self.nets.is_on(stack.component.id, &stack.number, net)
    }

    /// A net that nobody named has its name only until something joins it. So that it keeps it, the name is written at
    /// the pin that it comes from, or else at the next one that has room for it.
    pub(super) fn write_down(&mut self, path: &str, net: &NetName) -> Result<(), DraftError<P::Error>> {
        let Some(known) = self.nets.unnamed(net) else { return Ok(()) };
        let mut refused = None;
        for pin in &known.pins {
            let Some(component) = self.editor.component(pin.component) else { continue };
            let symbol = self.copies.catalog().symbol(component.symbol)?;
            let stack = Stack::new(component, symbol, &pin.number);
            if stack.uses().any(|(_, usage)| *usage != PinUse::Unused) {
                return Ok(());
            }
            let name = format!("{}.{}", component.reference, pin.number);
            match self.written(path, &name, &stack, net) {
                Ok(usage) => {
                    // A pin is not left open any more once others get its net.
                    let marks = stack.uses().map(|(number, _)| (number.clone(), None));
                    let pins = marks.chain([(stack.number.clone(), Some(usage))]).collect();
                    return Ok(self.set_pins(path, &stack, pins)?);
                }
                Err(error) => refused = refused.or(Some(error)),
            }
        }
        refused.map_or(Ok(()), |error| Err(error.into()))
    }

    /// The name with a wire that touches nothing else, because that would be connected, too.
    fn written(&mut self, path: &str, name: &str, stack: &Stack, net: &NetName) -> Result<PinUse, DocError> {
        let mut is_free =
            |length: &Length| stack.wires(*length).iter().all(|(place, wire, _)| self.is_free(stack, place, wire));
        let length = WIRES.into_iter().find(|length| is_free(length));
        let length = length.ok_or_else(|| invalid(path, format!("there is no room for a name at {name}")))?;
        Ok(PinUse::Net { net: net.clone(), length })
    }

    /// Refuses a pin that would stay connected without the names at it.
    fn refuse_held(&mut self, path: &str, name: &PinName, stack: &Stack) -> Result<(), DocError> {
        let refused = |reason: String| Err(invalid(path, format!("{} {reason}", name.0)));
        if let Some(net) = stack.pins().find_map(Pin::supply_net) {
            return refused(format!("is a hidden supply pin, which always belongs to {net}"));
        }
        for (place, end, _) in stack.wires(Length::ZERO).iter().filter(|(_, _, pin)| pin.connects()) {
            if let Some(thing) = self.others(stack, place.page, end).first() {
                return refused(self.held_by(thing.what));
            }
        }
        Ok(())
    }

    /// Says what connects a pin, and what can be done about it.
    pub(super) fn held_by(&self, what: What) -> String {
        let called = self.called(what);
        match what {
            What::Wire(_) => "is connected by a wire, which has to be deleted".to_owned(),
            What::Label(_) | What::Supply { .. } => format!("touches {called}, which has to be deleted"),
            What::Pin { .. } => format!("touches {called}, so one of the two has to be moved"),
        }
    }

    /// Gives the wire of a name another length. Where this unit stands, there is room for it already.
    pub(super) fn set_length(&mut self, path: &str, what: What, length: Length) -> Result<(), DocError> {
        let (What::Pin { unit, .. }, Some(stack)) = (what, self.stack_at(what)?) else { return Ok(()) };
        let Some(PinUse::Net { net, .. }) = stack.component.pins.get(&stack.number) else { return Ok(()) };
        let usage = PinUse::Net { net: net.clone(), length };
        for (place, wire, _) in stack.wires(length).iter().filter(|(place, ..)| place.unit != unit) {
            if !self.is_free(&stack, place, wire) {
                return Err(invalid(path, format!("there is no room for a name at {}", self.called(what))));
            }
        }
        let pins = BTreeMap::from([(stack.number.clone(), Some(usage))]);
        self.edit(CircuitEdit::SetPins { component: stack.component.id, pins })
    }

    /// Whether the wire of a name would touch nothing but what is at the pin anyway.
    fn is_free(&mut self, stack: &Stack, place: &UnitPlace, wire: &Line) -> bool {
        self.others(stack, place.page, wire).iter().all(|thing| thing.line.holds(wire.from))
    }

    /// What touches the line, apart from the pin itself.
    fn others(&mut self, stack: &Stack, page: PageId, line: &Line) -> Vec<Thing> {
        let Some(field) = self.field(page) else { return Vec::new() };
        let touching = field.touching(line).into_iter().map(|index| field.thing(index));
        touching.filter(|thing| !stack.is(thing.what)).cloned().collect()
    }

    fn set_pins(&mut self, path: &str, stack: &Stack, pins: BTreeMap<String, Option<PinUse>>) -> Result<(), DocError> {
        if pins.is_empty() {
            return Ok(());
        }
        for (_, usage) in stack.uses().filter(|(number, _)| pins.contains_key(*number)) {
            if let PinUse::Net { net, .. } = usage {
                self.nets.loosen(net);
            }
        }
        let edit = CircuitEdit::SetPins { component: stack.component.id, pins };
        self.edit(edit).map_err(|error| renamed(error, |_| path.to_owned()))
    }
}
