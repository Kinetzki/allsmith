use std::fmt;

/// A neutral name: the kind of a thing, and its position among its kind. Nothing that a user wrote gets into a file for
/// the router.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Label {
    Layer(usize),
    Component(usize),
    /// The pads of a component.
    Image(usize),
    Pin(usize),
    Padstack(usize),
    Net(usize),
    NetClass(usize),
    /// The shape of the vias that the router may lay.
    Via(usize),
    /// Such a via with the distances of a net class.
    ViaUse(usize),
    ViaRule(usize),
    /// What keeps the same distance from everything else.
    Distance(usize),
    Keepout(usize),
}

impl fmt::Display for Label {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (letter, index) = match *self {
            Self::Layer(index) => ('L', index),
            Self::Component(index) => ('C', index),
            Self::Image(index) => ('I', index),
            Self::Pin(index) => ('P', index),
            Self::Padstack(index) => ('T', index),
            Self::Net(index) => ('N', index),
            Self::NetClass(index) => ('W', index),
            Self::Via(index) => ('V', index),
            Self::ViaUse(index) => ('U', index),
            Self::ViaRule(index) => ('R', index),
            Self::Distance(index) => ('S', index),
            Self::Keepout(index) => ('K', index),
        };
        write!(f, "{letter}{}", index + 1)
    }
}
