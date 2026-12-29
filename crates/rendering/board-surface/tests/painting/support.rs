//! Small boards, their plates, and what somebody sees on them.

use std::{iter::repeat_n, sync::Arc};

use allsmith_board_solid::{BoardSolid, ShapeFiles, Shapes, Source};
use allsmith_board_surface::{colors, painted};
use allsmith_copper_geometry::testing::{self, Scene, long, mm, placed, points};
use allsmith_doc_model::EntityId;
use allsmith_electronics_model::*;
use allsmith_electronics_state::{BoardState, Outline};
use allsmith_kernel_proto::{Kernel, KernelError, KernelRequest, KernelResponse};
use allsmith_mesh_data::SceneShape;
use allsmith_sketch_outline::{Curve, Loop, Region as Area, Segment};

pub type Place = [f64; 2];

pub const SIDES: [Side; 2] = [Side::Front, Side::Back];
/// In square millimetres. Round edges consist of straight pieces.
pub const ROUNDED: f64 = 0.02;

/// A plate needs neither a kernel nor files.
struct Nothing;

impl Kernel for Nothing {
    fn call(&self, _: KernelRequest) -> Result<KernelResponse, KernelError> {
        unreachable!("only 3D shapes need the kernel")
    }
}

impl ShapeFiles for Nothing {
    fn content(&self, _: &ComponentModel) -> Result<Option<String>, String> {
        Ok(None)
    }

    fn step(&self, shape: &ComponentModel) -> Result<Vec<u8>, String> {
        Err(format!("there is no {}", shape.file))
    }

    fn prepared(&self, _: &str) -> Option<Vec<u8>> {
        None
    }

    fn keep_prepared(&self, _: &str, _: &[u8]) {}
}

/// The one that assemblies show.
pub fn plate(state: &BoardState) -> Arc<SceneShape> {
    let Outline::Closed { edge, cutouts } = &state.outline else { panic!("the board has an edge") };
    let line = |corners: &Vec<Point>| {
        let sides = corners.iter().zip(corners.iter().cycle().skip(1));
        let curves = sides.map(|(from, to)| Segment::line(from.mm(), to.mm()));
        Loop { curves: curves.map(|segment| Curve { entity: EntityId::new(), segment }).collect() }
    };
    let outline = Area::new(&line(edge), &cutouts.iter().map(line).collect::<Vec<_>>());
    let source = Source {
        board: state.board.id,
        outline: &outline,
        thickness: state.board.thickness,
        footprints: &state.footprints,
    };
    let shapes = Shapes::new(Arc::new(Nothing), Arc::new(Nothing));
    let board = BoardSolid::new(source, &shapes, None).unwrap();
    Arc::clone(&board.plate.solid.shape)
}

/// Openings are 0.2 mm larger than their pads, and solder mask covers all vias.
pub fn scene(copper_layers: u8, size: Place) -> Scene {
    let mut scene = Scene::new(copper_layers);
    scene.edge(&testing::rectangle([0.0, 0.0], size), &[]);
    scene.board.openings = Openings { mask_margin: long(0.2), covers_vias: [true; 2], ..Openings::default() };
    scene
}

/// Nothing is printed beside it.
pub fn add_pad(scene: &mut Scene, pad: Pad, [x, y]: Place, side: Side) {
    let mut footprint = testing::footprint(vec![pad]);
    footprint.reference_text.place.hidden = true;
    scene.footprint(placed(footprint, mm(x, y), 0, side));
}

pub fn add_rectangle(scene: &mut Scene, layer: &str, from: Place, to: Place) {
    scene.drawing(layer, testing::polygon(&testing::rectangle(from, to)), 0.0, true);
}

pub fn add_text(scene: &mut Scene, layer: &str, text: &str, [x, y]: Place) {
    let place = TextPlace { at: mm(x, y), angle: Angle::ZERO, style: TextStyle::BOARD, hidden: false };
    let text = LayerText { layer: layer.parse().unwrap(), text: text.into(), place };
    scene.board.texts.push(Arc::new(BoardText { id: MarkId::new(), text }));
}

pub fn state(scene: Scene) -> BoardState {
    let Scene { board, outline, footprints } = scene;
    BoardState {
        board: Arc::new(board),
        outline,
        footprints,
        open_connections: Vec::new(),
        areas: Vec::new(),
        bare_vias: Default::default(),
        problems: Vec::new(),
        is_settled: true,
    }
}

pub fn cut_out(scene: &mut Scene, from: Place, to: Place) {
    let Outline::Closed { cutouts, .. } = &mut scene.outline else { panic!("the board has an edge") };
    cutouts.push(points(&testing::rectangle(from, to)));
}

/// Both sides of the painted board. What holds for every painted board has been checked.
#[track_caller]
pub fn paint(state: &BoardState) -> [View; 2] {
    let shape = painted(&plate(state), state);
    let views = SIDES.map(|side| View::of(&shape, side));
    views.iter().for_each(View::check);
    views
}

/// What somebody sees who looks straight at one side.
pub struct View {
    pub surfaces: Vec<Surface>,
}

/// A triangle of the face on that side.
pub struct Surface {
    pub color: [u8; 3],
    /// Below the plain face, in whole micrometres.
    pub depth: i32,
    pub corners: [Place; 3],
}

impl Surface {
    /// In square millimetres, above zero when it runs counterclockwise as seen from the front.
    pub fn area(&self) -> f64 {
        let [a, b, c] = self.corners;
        turn(a, b, c) / 2.0
    }

    /// Also on its sides, because the middle of a rectangle lies between its two triangles.
    fn holds(&self, place: Place) -> bool {
        let [a, b, c] = self.corners;
        let turns = [turn(a, b, place), turn(b, c, place), turn(c, a, place)];
        turns.iter().all(|turn| *turn >= 0.0) || turns.iter().all(|turn| *turn <= 0.0)
    }

    fn middle(&self) -> Place {
        [0, 1].map(|axis| self.corners.iter().map(|corner| corner[axis]).sum::<f64>() / 3.0)
    }
}

fn turn(a: Place, b: Place, c: Place) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// One for each triangle.
pub fn colors_of(shape: &SceneShape) -> Vec<[u8; 3]> {
    shape.colors().iter().flat_map(|run| repeat_n(run.color, run.triangles as usize)).collect()
}

/// The plate's underside is its first face, and its top the second one.
pub fn index_of(side: Side) -> usize {
    match side {
        Side::Front => 1,
        Side::Back => 0,
    }
}

impl View {
    pub fn of(shape: &SceneShape, side: Side) -> Self {
        let mesh = shape.mesh();
        let face = mesh.faces[index_of(side)];
        let range = face.start as usize..(face.start + face.count) as usize;
        let colors = &colors_of(shape)[range.start / 3..range.end / 3];
        let top = mesh.positions.as_chunks::<3>().0.iter().map(|[_, _, z]| *z).fold(0.0, f32::max);
        let surfaces = mesh.indices[range].as_chunks::<3>().0.iter().zip(colors).map(|(corners, color)| {
            let corners = corners.map(|corner| mesh.positions.as_chunks::<3>().0[corner as usize]);
            let height = corners[0][2];
            let depth = if side == Side::Front { top - height } else { height };
            Surface {
                color: *color,
                depth: (depth * 1e3).round() as i32,
                corners: corners.map(|[x, y, _]| [f64::from(x), f64::from(y)]),
            }
        });
        Self { surfaces: surfaces.collect() }
    }

    /// From the highest to the lowest one.
    pub fn at(&self, place: Place) -> Vec<&Surface> {
        let mut surfaces: Vec<_> = self.surfaces.iter().filter(|surface| surface.holds(place)).collect();
        surfaces.sort_by_key(|surface| surface.depth);
        surfaces
    }

    pub fn seen(&self, place: Place) -> Option<[u8; 3]> {
        self.at(place).first().map(|surface| surface.color)
    }

    /// Of all that has this colour within an upright rectangle, in square millimetres.
    pub fn area(&self, color: [u8; 3], [left, bottom]: Place, [right, top]: Place) -> f64 {
        let is_inside = |surface: &&Surface| {
            let [x, y] = surface.middle();
            surface.color == color && (left..right).contains(&x) && (bottom..top).contains(&y)
        };
        self.surfaces.iter().filter(is_inside).map(|surface| surface.area().abs()).sum()
    }

    /// No place has two surfaces at the same depth, and below all of them lies the green, which is as large as the face.
    #[track_caller]
    fn check(&self) {
        let corners = || self.surfaces.iter().flat_map(|surface| surface.corners);
        let [low, high] = corners().fold([[f64::MAX; 2], [f64::MIN; 2]], |[low, high], [x, y]| {
            [[low[0].min(x), low[1].min(y)], [high[0].max(x), high[1].max(y)]]
        });
        for place in spread(low, high) {
            let surfaces = self.at(place);
            let depths: Vec<i32> = surfaces.iter().map(|surface| surface.depth).collect();
            assert!(depths.is_sorted_by(|upper, lower| upper < lower), "{place:?}: {depths:?}");
            if let Some(lowest) = surfaces.last() {
                assert_eq!((lowest.color, lowest.depth), (colors::GREEN, 20), "{place:?}");
            }
        }
    }
}

/// 2,000 places without a pattern.
fn spread([left, bottom]: Place, [right, top]: Place) -> impl Iterator<Item = Place> {
    let part = |index: u32, step: f64| (f64::from(index) * step).fract();
    (1..=2_000).map(move |index| {
        [left + part(index, 0.754_877_666) * (right - left), bottom + part(index, 0.569_840_291) * (top - bottom)]
    })
}
