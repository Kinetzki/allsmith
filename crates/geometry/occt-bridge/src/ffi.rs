//! The C++ boundary. Only plain data and shared shape handles cross it.

// `cxx` generates the unsafe glue for the functions declared here.
#![allow(unsafe_code)]

#[cxx::bridge(namespace = "allsmith")]
pub(crate) mod bridge {
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Frame {
        origin: [f64; 3],
        x_direction: [f64; 3],
        normal: [f64; 3],
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum SegmentKind {
        Line,
        Arc,
        Circle,
        /// As in the outlines of letters.
        Parabola,
    }

    /// One curve of a loop, in the direction the loop runs. Lines ignore the circle's fields,
    /// and a circle starts and ends at `start`. A parabola leaves `start` towards `center` and arrives at `end` from there.
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Segment {
        kind: SegmentKind,
        start: [f64; 2],
        end: [f64; 2],
        center: [f64; 2],
        radius: f64,
        clockwise: bool,
    }

    #[derive(Debug, Clone, PartialEq)]
    struct Loop {
        segments: Vec<Segment>,
    }

    /// The first loop is the outline, counter-clockwise. The others are holes, clockwise.
    #[derive(Debug, Clone, PartialEq)]
    struct Region {
        loops: Vec<Loop>,
    }

    /// `edges[i]` is the edge made from the i-th segment, counted through all regions.
    struct Profile {
        shape: SharedPtr<Shape>,
        edges: Vec<u32>,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Relation {
        /// The face is what remains of face `source`.
        Kept,
        /// The face was made from face, edge or vertex `source`.
        FromFace,
        FromEdge,
        FromVertex,
        /// The face closes a sweep where it starts or ends. `source` is the profile's face.
        Start,
        End,
    }

    /// Where a face of a result came from.
    #[derive(Debug, Clone, PartialEq)]
    struct Origin {
        face: u32,
        relation: Relation,
        /// Which input: 0 is the first, tools of a boolean follow from 1.
        operand: u32,
        source: u32,
        /// For edges and vertices, the input's faces that meet there.
        around: Vec<u32>,
    }

    struct Traced {
        shape: SharedPtr<Shape>,
        origins: Vec<Origin>,
    }

    struct Operand {
        shape: SharedPtr<Shape>,
    }

    /// `matrix` holds the first three rows of a rigid placement.
    struct Placed {
        shape: SharedPtr<Shape>,
        name: String,
        matrix: [f64; 12],
    }

    /// sRGB, for one of several items.
    struct ItemColor {
        item: u32,
        color: [u8; 3],
    }

    struct StepContent {
        solids: Vec<Operand>,
        left_out: u32,
    }

    struct ColoredContent {
        solids: Vec<Operand>,
        /// Red, green and blue of every face, solid after solid.
        colors: Vec<u8>,
        left_out: u32,
    }

    /// Climbs from the origin of `axis` along its normal, beginning at its X direction.
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Spiral {
        axis: Frame,
        radius: f64,
        /// How far it climbs in one turn.
        pitch: f64,
        turns: f64,
        left_handed: bool,
    }

    /// The side of a shaft or of a hole.
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct RoundFace {
        /// On the axis, where the face begins. The normal points along the face.
        begin: Frame,
        radius: f64,
        length: f64,
        is_hole: bool,
        /// Whether it goes all the way around. Openings in it may take up to half of it.
        is_whole: bool,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum BooleanKind {
        Union,
        Cut,
        Intersect,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum SurfaceType {
        Plane,
        Cylinder,
        Cone,
        Sphere,
        Torus,
        Other,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum CurveType {
        Line,
        Circle,
        Other,
    }

    #[derive(Debug, Clone, PartialEq)]
    struct FaceData {
        surface: SurfaceType,
        origin: [f64; 3],
        direction: [f64; 3],
        x_direction: [f64; 3],
        area: f64,
        /// Zero when the surface has none.
        radius: f64,
        /// Faces that share an edge with this one.
        neighbors: Vec<u32>,
    }

    #[derive(Debug, Clone, PartialEq)]
    struct EdgeData {
        curve: CurveType,
        start: [f64; 3],
        end: [f64; 3],
        origin: [f64; 3],
        direction: [f64; 3],
        x_direction: [f64; 3],
        length: f64,
        /// Zero when the curve has none.
        radius: f64,
        /// The faces on its left and right when walking from start to end on the outside. Just
        /// one when the edge lies within a single face, and more where solids touch at an edge.
        sides: Vec<u32>,
        /// Faces that touch only an end of the edge.
        at_start: Vec<u32>,
        at_end: Vec<u32>,
        /// Whether the sides meet without a crease, as where two flush blocks are joined.
        smooth: bool,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Measures {
        volume: f64,
        area: f64,
        /// Of gravity.
        center: [f64; 3],
        bounds_min: [f64; 3],
        bounds_max: [f64; 3],
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Bounds {
        min: [f64; 3],
        max: [f64; 3],
    }

    /// Positions in two lists of bodies.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct BodyPair {
        first: u32,
        second: u32,
    }

    /// How close two shapes come to each other, and where. Without end when that is further than was asked for.
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Distance {
        length: f64,
        first: [f64; 3],
        second: [f64; 3],
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct Range {
        start: u32,
        count: u32,
    }

    /// Faces and edges in the shape's own order.
    #[derive(Debug, Clone, PartialEq)]
    struct MeshData {
        positions: Vec<f32>,
        normals: Vec<f32>,
        indices: Vec<u32>,
        faces: Vec<Range>,
        edge_positions: Vec<f32>,
        edges: Vec<Range>,
    }

    /// Alternating x and y in the view's frame.
    #[derive(Debug, Clone, PartialEq)]
    struct Line2 {
        points: Vec<f64>,
    }

    /// What to draw beside the visible edges and outlines.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct MoreLines {
        /// Edges and outlines behind faces.
        hidden: bool,
        /// Visible edges where two faces join smoothly.
        smooth: bool,
    }

    #[derive(Debug, Clone, PartialEq)]
    struct ViewData {
        visible: Vec<Line2>,
        hidden: Vec<Line2>,
        smooth: Vec<Line2>,
    }

    /// A straight piece of an edge or an outline in the view's frame.
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Stretch {
        /// The same for all pieces of one edge, and for those of all outlines on one face.
        owner: u32,
        from: [f64; 2],
        to: [f64; 2],
    }

    /// Pieces with the same owner follow each other.
    #[derive(Debug, Clone, PartialEq)]
    struct ViewStretches {
        visible: Vec<Stretch>,
        hidden: Vec<Stretch>,
        smooth: Vec<Stretch>,
    }

    unsafe extern "C++" {
        include!("bridge.hxx");

        type Shape;

        fn prepare_process() -> Result<()>;

        fn make_profile(frame: &Frame, regions: &[Region]) -> Result<Profile>;
        fn make_path(frame: &Frame, segments: &[Segment]) -> Result<SharedPtr<Shape>>;

        fn extrude(profile: &Shape, vector: &[f64; 3]) -> Result<Traced>;
        fn revolve(profile: &Shape, origin: &[f64; 3], direction: &[f64; 3], degrees: f64) -> Result<Traced>;
        fn sweep(profile: &Shape, path: &Shape) -> Result<Traced>;
        fn coil(profile: &Shape, spiral: &Spiral) -> Result<Traced>;
        fn loft(profiles: &[Operand], ruled: bool) -> Result<Traced>;

        fn boolean(target: &Shape, tools: &[Operand], kind: BooleanKind) -> Result<Traced>;
        fn unify(shape: &Shape, kept_edges: &[u32]) -> Result<Traced>;

        fn fillet(body: &Shape, edges: &[u32], radius: f64) -> Result<Traced>;
        fn chamfer(body: &Shape, edges: &[u32], distance: f64) -> Result<Traced>;
        fn uneven_chamfer(body: &Shape, edges: &[u32], distance: f64, on: u32, second: f64) -> Result<Traced>;
        fn shell(body: &Shape, openings: &[u32], thickness: f64, outward: bool) -> Result<Traced>;

        fn transformed(shape: &Shape, matrix: &[f64; 12]) -> Result<Traced>;
        fn compound(parts: &[Operand]) -> Result<SharedPtr<Shape>>;

        fn face_count(shape: &Shape) -> u32;
        fn describe_faces(shape: &Shape) -> Result<Vec<FaceData>>;
        fn describe_edges(shape: &Shape) -> Result<Vec<EdgeData>>;
        fn measure(shape: &Shape) -> Result<Measures>;
        fn face_of(shape: &Shape, index: u32) -> Result<SharedPtr<Shape>>;
        fn edge_of(shape: &Shape, index: u32) -> Result<SharedPtr<Shape>>;
        fn round_face(shape: &Shape, index: u32) -> Result<RoundFace>;
        fn is_solid_around(shape: &Shape, circle: &Frame, radius: f64) -> Result<bool>;

        fn tessellate(shape: &Shape, linear: f64, degrees: f64) -> Result<MeshData>;
        fn meshed(shape: &Shape, linear: f64, degrees: f64) -> Result<SharedPtr<Shape>>;
        fn without_triangles(shape: &Shape) -> Result<SharedPtr<Shape>>;
        fn stored_mesh(bodies: &[Operand]) -> Result<MeshData>;

        fn write_step(items: &[Placed], colors: &[ItemColor]) -> Result<Vec<u8>>;
        fn read_step(bytes: &[u8]) -> Result<StepContent>;
        fn read_colored_step(bytes: &[u8], scale: &[f64; 3]) -> Result<ColoredContent>;
        fn write_meshed(bodies: &[Operand]) -> Result<UniquePtr<CxxString>>;
        fn read_meshed(bytes: &[u8]) -> Result<Vec<Operand>>;

        fn bounds(bodies: &[Operand]) -> Result<Bounds>;
        fn near_bodies(
            first: &[Operand],
            second: &[Operand],
            matrix: &[f64; 12],
            tolerance: f64,
        ) -> Result<Vec<BodyPair>>;
        fn nearest(
            first: &[Operand],
            second: &[Operand],
            matrix: &[f64; 12],
            limit: f64,
            strays: f64,
        ) -> Result<Distance>;

        fn project(items: &[Placed], view: &Frame, more: MoreLines, tolerance: f64) -> Result<ViewData>;
        fn project_meshed(items: &[Placed], view: &Frame, more: MoreLines) -> Result<ViewStretches>;
        fn outline(shape: &Shape, face: u32, view: &Frame, tolerance: f64) -> Result<Vec<Line2>>;
        fn points_along(shape: &Shape, edge: u32, tolerance: f64) -> Result<Vec<f64>>;
    }
}
