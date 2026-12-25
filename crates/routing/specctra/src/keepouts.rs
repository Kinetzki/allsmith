use std::fmt;

use allsmith_electronics_model::Forbidden;

use crate::{labels::Label, lists::Lists, surfaces::Surface};

/// Where the router must not go. It has no other word for copper without a net.
#[derive(Default)]
pub struct Keepouts {
    lists: Lists,
    count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kept {
    Out,
    TracksOut,
    ViasOut,
}

impl Kept {
    /// None when the area only forbids what the router does not lay.
    pub fn by(forbids: &Forbidden) -> Option<Self> {
        match (forbids.tracks, forbids.vias) {
            (true, true) => Some(Self::Out),
            (true, false) => Some(Self::TracksOut),
            (false, true) => Some(Self::ViasOut),
            (false, false) => None,
        }
    }
}

impl fmt::Display for Kept {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Out => "keepout",
            Self::TracksOut => "wire_keepout",
            Self::ViasOut => "via_keepout",
        })
    }
}

impl Keepouts {
    /// Every one has a name: the router drops those without one around the middle of a pad.
    pub fn add(&mut self, kept: Kept, layers: &[String], surfaces: Vec<Surface>, distance: Label) {
        for surface in surfaces.into_iter().map(Surface::without_line) {
            for layer in layers {
                let name = Label::Keepout(self.count);
                self.lists.add(format_args!("{kept} {name} ({}) (clearance_class {distance})", surface.on(layer)));
                self.count += 1;
            }
        }
    }

    pub fn into_text(self) -> String {
        self.lists.into_text()
    }
}
