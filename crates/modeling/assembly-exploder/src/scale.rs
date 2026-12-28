//! All limits are shares of the assembly's largest extent, so that a watch and a machine come apart alike.

/// The largest extent of an assembly, in millimetres.
#[derive(Clone, Copy)]
pub struct Scale(pub f64);

impl Scale {
    /// How far a part is clear of those it lay on once the assembly is fully apart (A463).
    pub fn gap(self) -> f64 {
        self.0 / 20.0
    }

    /// How far two parts can reach into each other and still lie on each other, as threads do.
    pub fn tolerance(self) -> f64 {
        self.0 / 2500.0
    }

    /// Between two lines at least. Parts that share less room than that only touch.
    pub fn finest(self) -> f64 {
        self.0 / 5000.0
    }

    /// Between two lines that look for walls.
    pub fn coarse(self) -> f64 {
        self.0 / 512.0
    }

    /// Up to this difference, equal parts are at the same height.
    pub fn level(self) -> f64 {
        self.0 / 1000.0
    }
}
