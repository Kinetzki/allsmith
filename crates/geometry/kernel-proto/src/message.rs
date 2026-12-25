use std::fmt;

use allsmith_doc_model::{BodyId, Feature, Transform};
use allsmith_mesh_data::Mesh;
use serde::{Deserialize, Serialize};

use crate::{KernelError, ProjectedView, SketchPlane, Topology, ViewRequest};

/// Identifies a part after some of its features were built. It is a hash of everything that
/// led there, so the same id always means the same geometry.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct StateId(pub [u8; 32]);

impl fmt::Debug for StateId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "StateId({:02x}{:02x}{:02x}{:02x})", self.0[0], self.0[1], self.0[2], self.0[3])
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedState {
    pub name: String,
    pub state: StateId,
    pub transform: Transform,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExchangeFormat {
    Step,
    /// Binary STL.
    Stl,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ShapeFile {
    /// A STEP file, to be scaled along its x, y and z.
    Step {
        #[serde(with = "serde_bytes")]
        file: Vec<u8>,
        scale: [f64; 3],
    },
    /// What an earlier answer returned as `prepared`.
    Prepared(#[serde(with = "serde_bytes")] Vec<u8>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum KernelRequest {
    Ping,
    /// Builds `feature` on top of `input` (`None` for an empty part) and keeps the result as
    /// `output`. A sketch arrives with its points already solved.
    Build {
        input: Option<StateId>,
        output: StateId,
        feature: Box<Feature>,
        /// The STEP file of an `Imported` feature.
        #[serde(with = "serde_bytes")]
        import: Option<Vec<u8>>,
    },
    /// Keeps the 3D shape of a component as `output`, with one body for each of its solids.
    LoadShape {
        output: StateId,
        shape: ShapeFile,
    },
    Tessellate {
        state: StateId,
        tolerance: Tolerance,
    },
    Topology {
        state: StateId,
    },
    /// Reports overlapping volume between items of different groups. Touching is not interference.
    /// Stops after a few seconds; the answer then says where the next request goes on.
    Interference {
        items: Vec<PlacedState>,
        /// The group of each item. Items of one group are not compared with each other.
        groups: Vec<u32>,
        /// Pairs of items are counted through; 0 is the first.
        from: u64,
    },
    ProjectView {
        items: Vec<PlacedState>,
        view: ViewRequest,
    },
    Export {
        items: Vec<PlacedState>,
        format: ExchangeFormat,
    },
}

/// Tessellation accuracy: maximum distance in millimetres and angle in degrees.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Tolerance {
    pub linear: f64,
    pub angular: f64,
}

impl Default for Tolerance {
    fn default() -> Self {
        Self { linear: 0.1, angular: 15.0 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BodyMesh {
    pub body: BodyId,
    pub mesh: Mesh,
}

/// `a` and `b` index into the request's items.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Overlap {
    pub a: u32,
    pub b: u32,
    pub volume: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum KernelResponse {
    Pong,
    Built {
        /// Where the built feature lies, if it is a sketch. Later features can change or remove
        /// the face it was drawn on, so this cannot be read from the finished part.
        sketch_plane: Option<SketchPlane>,
        /// What the user should know although the feature was built.
        remark: Option<String>,
    },
    Shape {
        /// All solids in one mesh, without lines for edges.
        mesh: Mesh,
        /// sRGB, one for each face of the mesh.
        colors: Vec<[u8; 3]>,
        /// The same shape in a form that loads much faster. Only for a STEP file.
        #[serde(with = "serde_bytes")]
        prepared: Option<Vec<u8>>,
        /// How many shapes of the file are no solids or could not be read.
        left_out: u32,
    },
    Meshes(Vec<BodyMesh>),
    Topology(Topology),
    /// `next` is the first pair that is still to be compared.
    Overlaps {
        found: Vec<Overlap>,
        next: Option<u64>,
    },
    View(ProjectedView),
    File(#[serde(with = "serde_bytes")] Vec<u8>),
}

/// What actually crosses the pipe. `id` pairs a reply with its request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RequestFrame {
    pub id: u64,
    pub request: KernelRequest,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResponseFrame {
    pub id: u64,
    pub result: Result<KernelResponse, KernelError>,
}
