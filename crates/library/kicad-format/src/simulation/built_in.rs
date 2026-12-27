//! The models that KiCad has built in, as texts for the simulator. They go through the same filter as those of a file.

use super::{
    notation::{in_spice, written},
    params::Params,
    pins::{Names, Others, names},
};

/// A lone sign could be taken for a part of a formula, so nets are not called like that.
pub const ENDS: [(&str, &str); 2] = [("+", "P"), ("-", "N")];

pub struct Text {
    pub entry: String,
    pub lines: Vec<String>,
    /// None when the reader of models gives it the usual ones of its kind.
    pub names: Option<Names>,
    pub others: Others,
    /// That it takes from outside, when it is nothing but a size.
    pub size: Option<f64>,
}

impl Text {
    fn model(entry: &str, word: &str, settings: &[String]) -> Self {
        let lines = vec![model(entry, word, settings)];
        Self { entry: entry.to_owned(), lines, names: None, others: Others::InOrder, size: None }
    }

    /// A part of its own, with these lines in it.
    fn part(entry: &str, names: Names, settings: &str, inside: Vec<String>) -> Self {
        let head = format!(".subckt {entry} {}{settings}", nets(&names));
        let lines = [head].into_iter().chain(inside).chain([".ends".to_owned()]).collect();
        Self { entry: entry.to_owned(), lines, names: Some(names), others: Others::InOrder, size: None }
    }

    /// One element of the simulator, and what somebody has written behind its nets.
    pub fn element(entry: &str, letter: char, names: Names, text: &str) -> Self {
        let line = format!("{letter}1 {} {text}", nets(&names));
        Self::part(entry, names, "", vec![line])
    }
}

/// A resistor, a capacitor or an inductor.
pub fn passive(entry: &str, letter: char, size: f64) -> Text {
    Text { size: Some(size), ..Text::model(entry, &letter.to_string(), &[]) }
}

pub fn potentiometer(entry: &str, resistance: f64, position: f64) -> Text {
    let names = names(&[("r0", "r0"), ("wiper", "wiper"), ("r1", "r1")]);
    let settings = format!(" params: r={} pos={}", written(resistance), written(position));
    // At its ends as well, there is something left between the wiper and the end.
    let halves = ["R1 r0 wiper {r*max(pos,1u)}", "R2 wiper r1 {r*max(1-pos,1u)}"];
    Text::part(entry, names, &settings, halves.map(str::to_owned).to_vec())
}

/// None when there is no such kind here. `has_last` says whether the symbol has a pin for the last one of the model,
/// which most parts have joined to another one inside.
pub fn device(entry: &str, device: &str, kind: &str, params: &Params, has_last: bool) -> Option<Text> {
    let value = |name: &str| params.get(name).map(in_spice);
    let renamed = |pairs: &[(&str, &str)]| {
        let new = |name: &str| pairs.iter().find(|(old, _)| old.eq_ignore_ascii_case(name)).map(|(_, new)| *new);
        let kept = params.values.iter().filter(|(name, value)| !(name == "ic" && value == "none"));
        kept.map(|(name, value)| format!("{}={}", new(name).unwrap_or(name), in_spice(value))).collect::<Vec<_>>()
    };
    let gain = || value("gain").unwrap_or_else(|| "1".to_owned());
    let ports = || names(&[("+", "P"), ("-", "N"), ("C+", "CP"), ("C-", "CN")]);
    Some(match (device, kind) {
        ("SW", "V") => Text::model(entry, "SW", &renamed(&[("thr", "vt"), ("his", "vh")])),
        ("SW", "I") => Text::model(entry, "CSW", &renamed(&[("thr", "it"), ("his", "ih")])),
        ("TLINE", "") => {
            let names = names(&[("1+", "P1"), ("1-", "N1"), ("2+", "P2"), ("2-", "N2")]);
            Text::element(entry, 'T', names, &renamed(&[]).join(" "))
        }
        ("E", "") => Text::element(entry, 'E', ports(), &gain()),
        ("G", "") => Text::element(entry, 'G', ports(), &gain()),
        _ => semiconductor(entry, &Kind::of(device, kind)?, params, has_last),
    })
}

struct Kind {
    /// With which the line of such an element begins.
    letter: char,
    /// What the simulator calls it.
    word: &'static str,
    /// What it needs besides its numbers.
    setting: Option<&'static str>,
    pins: &'static [&'static str],
    /// The numbers of the part itself, which do not belong to its model.
    own: &'static [&'static str],
}

impl Kind {
    fn of(device: &str, kind: &str) -> Option<Self> {
        let (word, by_kind) = match device {
            "D" => ("D", ""),
            "NPN" => ("NPN", "GUMMELPOON"),
            "PNP" => ("PNP", "GUMMELPOON"),
            "NJFET" => ("NJF", "SHICHMANHODGES"),
            "PJFET" => ("PJF", "SHICHMANHODGES"),
            "NMOS" => ("NMOS", "VDMOS"),
            "PMOS" => ("PMOS", "VDMOS"),
            _ => return None,
        };
        let setting = match if kind.is_empty() { by_kind } else { kind } {
            "" | "GUMMELPOON" | "SHICHMANHODGES" | "MOS1" => None,
            "PARKERSKELLERN" | "MOS2" => Some("level=2"),
            "MOS3" => Some("level=3"),
            "BSIM3" => Some("level=8"),
            "BSIM4" => Some("level=14"),
            "VDMOS" if word == "NMOS" => Some("nchan"),
            "VDMOS" => Some("pchan"),
            _ => return None,
        };
        let is_power = matches!(setting, Some("nchan" | "pchan"));
        Some(match word {
            "D" => Self {
                letter: 'D',
                word,
                setting,
                pins: &["A", "K"],
                own: &["area", "l", "lm", "lp", "m", "pj", "temp", "w", "wm", "wp"],
            },
            "NPN" | "PNP" => Self {
                letter: 'Q',
                word,
                setting,
                pins: &["C", "B", "E", "S"],
                own: &["area", "areab", "areac", "m", "temp"],
            },
            "NJF" | "PJF" => Self { letter: 'J', word, setting, pins: &["D", "G", "S"], own: &["area", "m", "temp"] },
            _ if is_power => Self { letter: 'M', word: "VDMOS", setting, pins: &["D", "G", "S"], own: &["m", "temp"] },
            _ => Self {
                letter: 'M',
                word,
                setting,
                pins: &["D", "G", "S", "B"],
                own: &["ad", "as", "l", "m", "nrd", "nrs", "pd", "ps", "temp", "w"],
            },
        })
    }
}

fn semiconductor(entry: &str, kind: &Kind, params: &Params, has_last: bool) -> Text {
    let is_own = |(name, _): &&(String, String)| kind.own.iter().any(|own| own.eq_ignore_ascii_case(name));
    let (own, others): (Vec<_>, Vec<_>) = params.values.iter().partition(is_own);
    let pair = |(name, value): &(String, String)| format!("{name}={}", in_spice(value));
    let settings: Vec<String> =
        kind.setting.map(str::to_owned).into_iter().chain(others.into_iter().map(pair)).collect();
    let has_fourth = has_last && kind.pins.len() == 4;
    if own.is_empty() && params.flags.is_empty() && !has_fourth {
        return Text::model(entry, kind.word, &settings);
    }
    let pins: Vec<(&str, &str)> =
        kind.pins.iter().take(if has_fourth { 4 } else { 3 }).map(|pin| (*pin, *pin)).collect();
    let names = names(&pins);
    let needs_body = kind.letter == 'M' && kind.pins.len() == 4 && !has_fourth;
    let body = if needs_body { " S" } else { "" };
    let rest: Vec<String> = own.into_iter().map(pair).chain(params.flags.iter().cloned()).collect();
    let line = format!("{}1 {}{body} M {}", kind.letter, nets(&names), rest.join(" "));
    Text::part(entry, names, "", vec![line, model("M", kind.word, &settings)])
}

fn model(name: &str, word: &str, settings: &[String]) -> String {
    let settings = if settings.is_empty() { String::new() } else { format!("({})", settings.join(" ")) };
    format!(".model {name} {word}{settings}")
}

fn nets(names: &Names) -> String {
    names.iter().map(|(_, own)| own.as_str()).collect::<Vec<_>>().join(" ")
}
