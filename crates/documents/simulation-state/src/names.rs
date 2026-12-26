use allsmith_electronics_model::NetName;

/// The 0 V net, in the simulator's language.
pub const ZERO: &str = "0";

/// Nets and components have other names in the simulator's language than in the circuit. So no text of anybody's gets
/// there, and any character can be in a name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Names {
    /// Without the 0 V net. The first is `n1`.
    pub nets: Vec<NetName>,
    /// References of the components. The first is `r1`, `c1` or `l1`, depending on what it is.
    pub components: Vec<String>,
    /// Those of the test setup. The first is `v1`.
    pub sources: Vec<String>,
}

/// What a name of the simulator stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Named<'a> {
    Net(&'a NetName),
    Component(&'a str),
    Source(&'a str),
}

impl Names {
    pub fn of_net(index: usize) -> String {
        format!("n{}", index + 1)
    }

    pub fn of_component(letter: char, index: usize) -> String {
        format!("{letter}{}", index + 1)
    }

    pub fn of_source(index: usize) -> String {
        format!("v{}", index + 1)
    }

    pub fn find(&self, name: &str) -> Option<Named<'_>> {
        let (letter, number) = name.split_at_checked(1)?;
        let index = number.parse::<usize>().ok()?.checked_sub(1)?;
        match letter {
            "n" => self.nets.get(index).map(Named::Net),
            "r" | "c" | "l" => self.components.get(index).map(|reference| Named::Component(reference)),
            "v" => self.sources.get(index).map(|name| Named::Source(name)),
            _ => None,
        }
    }
}
