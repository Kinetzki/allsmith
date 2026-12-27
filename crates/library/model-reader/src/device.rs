//! `.model` statements.

use std::mem;

use crate::{
    ModelKind,
    formula::{Formula, Operator},
    names,
    number::Number,
    spelling::Speller,
    trouble::Problem,
    words::Words,
};

/// Kinds of MOS transistors that have the same number in the simulator as elsewhere. 7 is a BSIM3 of PSpice, which the
/// simulator knows. 5 and 6 are something else in PSpice.
const LEVELS: [f64; 8] = [1.0, 2.0, 3.0, 7.0, 8.0, 14.0, 49.0, 54.0];

/// With these the simulator takes a diode for one of LTspice's ideal ones, and forgets its area.
const IDEAL: [&str; 9] = ["epsilon", "ilimit", "revepsilon", "revilimit", "roff", "ron", "rrev", "vfwd", "vrev"];

/// How the value of a capacitor or an inductor follows the temperature.
const BY_TEMPERATURE: &[&str] = &["t_measured", "tc1", "tc2", "tnom"];

/// The same for a resistor, which may also have a temperature of its own.
const BY_OWN_TEMPERATURE: &[&str] = &["t_abs", "t_measured", "t_rel_global", "tc1", "tc2", "tce", "tnom"];

pub struct Device {
    pub kind: ModelKind,
    /// How the simulator calls the kind.
    word: &'static str,
    channel: Option<&'static str>,
    values: Vec<(String, Formula)>,
    /// What says nothing about how it behaves.
    pub left_out: Vec<String>,
}

impl Device {
    pub fn read(words: &mut Words) -> Result<Self, String> {
        let given = words.word();
        let Some((kind, word)) = kind_of(given) else {
            return Err(format!("models of the kind `{given}` are not supported"));
        };
        let mut device = Self { kind, word, channel: None, values: Vec::new(), left_out: Vec::new() };
        loop {
            words.skip_marks();
            if words.is_empty() {
                break;
            }
            let name = words.word();
            if words.eat('=') {
                let is_text = ["mfg", "type"].contains(&names::key(name).as_str());
                let text = if is_text { words.quoted() } else { None };
                let text = text.or_else(|| (is_text && !words.is_at_value()).then(|| words.word()));
                match text {
                    Some(text) => device.left_out.push(format!("{name}={text}")),
                    None => device.values.push((names::identifier(name)?.to_owned(), Formula::read(words)?)),
                }
            } else if let Some(channel) = device.channel_of(name) {
                device.channel = Some(channel);
            } else {
                return Err(format!("`{name}` is not understood"));
            }
        }
        device.settle()?;
        Ok(device)
    }

    fn channel_of(&self, word: &str) -> Option<&'static str> {
        ["nchan", "pchan"].into_iter().find(|channel| self.is_vdmos() && channel.eq_ignore_ascii_case(word))
    }

    pub fn is_vdmos(&self) -> bool {
        self.word == "VDMOS"
    }

    /// Puts what the simulator would misunderstand in a form that it does not.
    fn settle(&mut self) -> Result<(), String> {
        match self.kind {
            ModelKind::Switch => self.settle_switch(["von", "voff"], ["vt", "vh"], "1"),
            ModelKind::CurrentSwitch => self.settle_switch(["ion", "ioff"], ["it", "ih"], "1m"),
            ModelKind::Resistor => self.settle_factor("r", &[], BY_OWN_TEMPERATURE),
            ModelKind::Capacitor => self.settle_factor("c", &["vc1", "vc2"], BY_TEMPERATURE),
            ModelKind::Inductor => self.settle_factor("l", &["il1", "il2"], BY_TEMPERATURE),
            ModelKind::Diode if IDEAL.iter().any(|name| self.value(name).is_some()) => {
                Err("ideal diodes of LTspice are not supported".to_owned())
            }
            ModelKind::Nmos | ModelKind::Pmos if self.is_vdmos() => {
                self.kind = if self.channel == Some("pchan") { ModelKind::Pmos } else { ModelKind::Nmos };
                Ok(())
            }
            ModelKind::Nmos | ModelKind::Pmos => {
                let level = self.value("level").map_or(Some(1.0), Formula::as_number);
                let is_known = level.is_some_and(|level| LEVELS.contains(&level));
                if is_known { Ok(()) } else { Err("MOS transistors of this LEVEL are not supported".to_owned()) }
            }
            _ => Ok(()),
        }
    }

    fn value(&self, name: &str) -> Option<&Formula> {
        self.values.iter().find(|(other, _)| other.eq_ignore_ascii_case(name)).map(|(_, value)| value)
    }

    /// A switch between two limits, or one with a threshold. The simulator reads memory that it has not set when one of
    /// the four values is missing.
    fn settle_switch(&mut self, limits: [&str; 2], threshold: [&str; 2], on: &str) -> Result<(), String> {
        let has = |names: [&str; 2]| names.iter().any(|name| self.value(name).is_some());
        let has_limits = match (has(limits), has(threshold)) {
            (true, true) => return Err("a switch has either limits or a threshold".to_owned()),
            (false, false) => ["VSWITCH", "ISWITCH"].contains(&self.word),
            (has_limits, _) => has_limits,
        };
        let usual = if has_limits {
            [("ron", "1"), ("roff", "1meg"), (limits[0], on), (limits[1], "0")]
        } else {
            [("ron", "1"), ("roff", "1e12"), (threshold[0], "0"), (threshold[1], "0")]
        };
        if let Some((name, _)) = self.values.iter().find(|(name, _)| !is_one_of(name, &usual.map(|(name, _)| name))) {
            return Err(format!("`{name}=` is not supported for a switch"));
        }
        if self.value(threshold[1]).and_then(Formula::as_number).is_some_and(|hysteresis| hysteresis < 0.0) {
            return Err("LTspice's switches with a soft change are not supported".to_owned());
        }
        let value = |(name, usual)| match self.value(name) {
            Some(value) => Ok(value.clone()),
            None => Number::at_start(usual).map(|(number, _)| Formula::Number(number)),
        };
        let [ron, roff, on, off] = usual;
        let mut values = [value(ron)?, value(roff)?, value(on)?, value(off)?];
        if has_limits {
            values = with_lower_first(values);
        }
        self.values = usual.iter().map(|(name, _)| (*name).to_owned()).zip(values).collect();
        self.word = match (self.kind, has_limits) {
            (ModelKind::Switch, true) => "VSWITCH",
            (ModelKind::Switch, false) => "SW",
            (_, true) => "ISWITCH",
            (_, false) => "CSW",
        };
        Ok(())
    }

    /// The simulator takes the factor of the value for the value itself, and does not know that one may depend on the
    /// voltage or the current.
    fn settle_factor(&mut self, factor: &str, zeros: &[&str], others: &[&str]) -> Result<(), String> {
        for (name, value) in mem::take(&mut self.values) {
            let expected = if name.eq_ignore_ascii_case(factor) {
                Some(1.0)
            } else if is_one_of(&name, zeros) {
                Some(0.0)
            } else {
                None
            };
            match expected {
                Some(neutral) if value.as_number() == Some(neutral) => {}
                Some(neutral) => return Err(format!("`{name}=` other than {neutral} is not supported")),
                None if is_one_of(&name, others) => self.values.push((name, value)),
                None => return Err(format!("`{name}=` is not supported here")),
            }
        }
        Ok(())
    }

    pub fn write(&self, name: &str, speller: &mut Speller) -> Result<String, Problem> {
        let mut words: Vec<String> = self.channel.into_iter().map(str::to_owned).collect();
        for (name, value) in &self.values {
            words.push(format!("{name}={}", speller.value(value)?));
        }
        let values = if words.is_empty() { String::new() } else { format!("({})", words.join(" ")) };
        Ok(format!(".model {name} {}{values}", self.word))
    }
}

/// The simulator never gives a switch with limits less than its `ron`, also when that is the higher one. Written the
/// other way round it is the same switch.
fn with_lower_first([ron, roff, on, off]: [Formula; 4]) -> [Formula; 4] {
    if let (Some(first), Some(second)) = (ron.as_number(), roff.as_number()) {
        return if first > second { [roff, ron, off, on] } else { [ron, roff, on, off] };
    }
    if let (Formula::Call(lower, of), Formula::Call(higher, of_these)) = (&ron, &roff)
        && (&**lower, &**higher) == ("min", "max")
        && of == of_these
    {
        return [ron, roff, on, off];
    }
    let is_turned = Formula::Chain(Box::new(ron.clone()), vec![(Operator::Greater, roff.clone())]);
    let call =
        |name: &str, given: &[&Formula]| Formula::Call(name.to_owned(), given.iter().copied().cloned().collect());
    [
        call("min", &[&ron, &roff]),
        call("max", &[&ron, &roff]),
        call("if", &[&is_turned, &off, &on]),
        call("if", &[&is_turned, &on, &off]),
    ]
}

fn is_one_of(name: &str, names: &[&str]) -> bool {
    names.iter().any(|other| other.eq_ignore_ascii_case(name))
}

fn kind_of(word: &str) -> Option<(ModelKind, &'static str)> {
    Some(match word.to_ascii_uppercase().as_str() {
        "D" => (ModelKind::Diode, "D"),
        "NPN" => (ModelKind::Npn, "NPN"),
        "PNP" => (ModelKind::Pnp, "PNP"),
        "LPNP" => (ModelKind::Pnp, "LPNP"),
        "NMOS" => (ModelKind::Nmos, "NMOS"),
        "PMOS" => (ModelKind::Pmos, "PMOS"),
        "VDMOS" => (ModelKind::Nmos, "VDMOS"),
        "NJF" => (ModelKind::Njf, "NJF"),
        "PJF" => (ModelKind::Pjf, "PJF"),
        "R" | "RES" => (ModelKind::Resistor, "R"),
        "C" | "CAP" => (ModelKind::Capacitor, "C"),
        "L" | "IND" => (ModelKind::Inductor, "L"),
        "VSWITCH" => (ModelKind::Switch, "VSWITCH"),
        "SW" => (ModelKind::Switch, "SW"),
        "ISWITCH" => (ModelKind::CurrentSwitch, "ISWITCH"),
        "CSW" => (ModelKind::CurrentSwitch, "CSW"),
        _ => return None,
    })
}
