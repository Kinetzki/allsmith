use allsmith_electronics_model::{AreaId, CopperLayer, NetName, Region};

/// The copper of an area on one layer, after everything else has got its room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilledArea {
    pub area: AreaId,
    pub layer: CopperLayer,
    pub net: Option<NetName>,
    /// None of them touches another. There are none when the area could not be filled.
    pub pieces: Vec<Region>,
    /// Pieces that were taken away because nothing connects them. A new track or via can bring them back.
    pub islands: Vec<Region>,
    /// Stands for everything that pieces and islands depend on. With the same one, they need not be worked out again.
    pub mark: u64,
}
