use allsmith_electronics_model::NetName;

/// The 0 V net, in the simulator's language.
pub const ZERO: &str = "0";

/// Nets and components have other names in the simulator's language than in the circuit. So no text of anybody's gets
/// there, and any character can be in a name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Names {
    /// Without the 0 V net. The first is `n1`.
    pub nets: Vec<NetName>,
    /// References of the components. The first is `r1`, `c1` or `l1`, depending on what it is, and `x1` with a model. A
    /// component with several copies of its model is there as often.
    pub components: Vec<String>,
    /// Those of the test setup. The first is `v1` or `i1`, with its inner resistance `rinner1` behind the net `inner1`.
    pub sources: Vec<String>,
    /// Those of the test setup. The first is `rload1` or `iload1`.
    pub loads: Vec<String>,
    /// Pins such as `R1.1`, whose current is recorded. For the first, a source `vp1` of 0 V stands between its net and
    /// `p1`, because the simulator only knows currents through sources.
    pub pins: Vec<String>,
}

/// What a name of the simulator stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Named<'a> {
    Net(&'a NetName),
    Component(&'a str),
    Source(&'a str),
    Load(&'a str),
    Pin(&'a str),
}

impl Names {
    pub fn of_net(index: usize) -> String {
        format!("n{}", index + 1)
    }

    pub fn of_component(letter: char, index: usize) -> String {
        format!("{letter}{}", index + 1)
    }

    pub fn of_source(letter: char, index: usize) -> String {
        format!("{letter}{}", index + 1)
    }

    /// Of the net between a source and its inner resistance.
    pub fn of_inner_net(index: usize) -> String {
        format!("inner{}", index + 1)
    }

    pub fn of_load(letter: char, index: usize) -> String {
        format!("{letter}load{}", index + 1)
    }

    pub fn of_model(index: usize) -> String {
        format!("m{}", index + 1)
    }

    /// Of the source that measures the current into a pin.
    pub fn of_probe(index: usize) -> String {
        format!("vp{}", index + 1)
    }

    /// Of the net between that source and the pin.
    pub fn of_pin(index: usize) -> String {
        format!("p{}", index + 1)
    }

    pub fn find(&self, name: &str) -> Option<Named<'_>> {
        // What is inside a model stands behind its component, such as the net `x5.x1.out` or the resistor `r.x5.x1.r1`.
        if name.contains('.') {
            return self.find(name.split('.').find(|part| part.starts_with('x'))?);
        }
        let (kind, number) = name.split_at(name.find(|letter: char| letter.is_ascii_digit())?);
        let index = number.parse::<usize>().ok()?.checked_sub(1)?;
        match kind {
            "n" => self.nets.get(index).map(Named::Net),
            "r" | "c" | "l" | "x" => self.components.get(index).map(|reference| Named::Component(reference)),
            "v" | "i" | "inner" | "rinner" => self.sources.get(index).map(|name| Named::Source(name)),
            "rload" | "iload" => self.loads.get(index).map(|name| Named::Load(name)),
            "vp" | "p" => self.pins.get(index).map(|pin| Named::Pin(pin)),
            _ => None,
        }
    }
}
