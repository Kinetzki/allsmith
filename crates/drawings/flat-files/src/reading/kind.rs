use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a sketch does not take from a DXF file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "FlatFileKind")]
pub enum Kind {
    Text,
    Dimension,
    /// A hatch or a filled area.
    Filling,
    Point,
    Picture,
    /// A 3D shape.
    Solid,
    /// A spline without the numbers that it takes to draw it.
    Spline,
    /// On a layer that is switched off, or hidden by itself.
    Hidden,
    /// On the print layout.
    PrintLayout,
    /// In a plane that is not that of the drawing.
    Tilted,
    /// A block whose content is in another file.
    OtherFile,
    /// In blocks within blocks beyond a depth that nobody draws.
    TooDeep,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "LeftOutOfFlatFile")]
pub struct LeftOut {
    pub kind: Kind,
    #[ts(type = "number")]
    pub count: usize,
}

impl Kind {
    /// By the name that entities have in the file, in capitals.
    pub(super) fn of(entity: &[u8]) -> Self {
        match entity {
            b"TEXT" | b"MTEXT" | b"RTEXT" | b"ATTRIB" | b"ACAD_TABLE" => Self::Text,
            b"DIMENSION" | b"LEADER" | b"MULTILEADER" | b"MLEADER" | b"TOLERANCE" => Self::Dimension,
            b"HATCH" | b"MPOLYGON" | b"SOLID" | b"TRACE" => Self::Filling,
            b"POINT" => Self::Point,
            b"IMAGE" | b"WIPEOUT" | b"OLEFRAME" | b"OLE2FRAME" | b"PDFUNDERLAY" => Self::Picture,
            b"3DFACE" | b"3DSOLID" | b"BODY" | b"REGION" | b"MESH" | b"SURFACE" | b"HELIX" => Self::Solid,
            b"VIEWPORT" => Self::PrintLayout,
            _ => Self::Other,
        }
    }
}
