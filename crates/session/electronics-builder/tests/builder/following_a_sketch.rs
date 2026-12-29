//! Boards that take their outline from a sketch of a part (D35).

use std::sync::Arc;

use allsmith_doc_model::{
    DocError, EntityId, Feature, FeatureId, FeatureKind, Part, PartId, PlaneRef, Point2, Project, Sketch, SketchEntity,
    SketchGeometry,
};
use allsmith_electronics_builder::{BoardVersion, ElectronicsState, Refusal, SolveSketch, follow_and_update, update};
use allsmith_electronics_model::{
    BoardOutline, Bounds, CopperLayer, Point, Track,
    testing::{Sample, track},
};
use allsmith_electronics_state::Outline;

/// As if no sketch had constraints.
const AS_DRAWN: SolveSketch<'static> = &|_, feature| match &feature.kind {
    FeatureKind::Sketch { sketch } => Ok(sketch.clone()),
    _ => Err("it is not a sketch".to_owned()),
};

const CORNERS: [Point2; 4] = [[0.0, 0.0], [50.0, 0.0], [50.0, 30.0], [0.0, 30.0]];

/// A closed line through the corners around a round hole.
fn plate(corners: &[Point2], hole: Point2) -> Sketch {
    let mut entities = Vec::new();
    let mut add = |geometry| {
        let id = EntityId::new();
        entities.push(SketchEntity { id, construction: false, geometry });
        id
    };
    let points: Vec<_> = corners.iter().map(|at| add(SketchGeometry::Point { at: *at })).collect();
    for (start, end) in points.iter().zip(points.iter().cycle().skip(1)) {
        add(SketchGeometry::Line { start: *start, end: *end });
    }
    let center = add(SketchGeometry::Point { at: hole });
    add(SketchGeometry::Circle { center, radius: 1.5 });
    Sketch { plane: PlaneRef::Xy { offset: 0.0 }, entities, constraints: Vec::new() }
}

fn sketch_of(project: &mut Project) -> &mut Sketch {
    match &mut project.parts[0].features[0].kind {
        FeatureKind::Sketch { sketch } => sketch,
        _ => panic!("it is a sketch"),
    }
}

struct Bench {
    project: Project,
    state: ElectronicsState,
}

impl Bench {
    /// Two components and a track on a board that follows a sketch of 50 x 30 mm with a hole at (5, 5).
    fn new() -> Self {
        let sample = Sample::new().with("R", &["R1", "R2"]);
        let kind = FeatureKind::Sketch { sketch: plate(&CORNERS, [5.0, 5.0]) };
        let feature = Feature { id: FeatureId::new(), name: "Outline".into(), kind };
        let mut board = sample.board();
        board.tracks = track("SDA", CopperLayer::FRONT, &[Point::um(30_000, 5_000), Point::um(45_000, 25_000)]);
        let mut project = Project::new("Test");
        let part = Part { id: PartId::new(), name: "Case".into(), left_out_of_export: false, features: vec![feature] };
        board.outline = BoardOutline::Sketch { part: part.id, sketch: part.features[0].id };
        project.parts.push(part);
        project.circuits.push(Arc::new(sample.circuit));
        (project.symbols, project.footprints) = (sample.symbols, sample.footprints);
        project.boards.push(Arc::new(board));
        let state = update(&project, &ElectronicsState::default(), AS_DRAWN);
        Self { project, state }
    }

    fn change(&mut self, solve: SolveSketch<'_>, change: impl FnOnce(&mut Project)) -> Result<(), Refusal> {
        let mut project = self.project.clone();
        change(&mut project);
        self.state = follow_and_update(&mut project, &self.state, solve)?;
        self.project = project;
        Ok(())
    }

    fn board(&self) -> &Arc<BoardVersion> {
        self.state.boards.values().next().unwrap()
    }

    /// The size of the board, the places of its holes, and otherwise why it has no outline.
    fn outline(&self) -> Result<([f64; 2], Vec<[f64; 2]>), String> {
        match &self.board().state().outline {
            Outline::Closed { edge, cutouts } => {
                let bounds = |path: &[Point]| Bounds::of(path.iter().copied()).unwrap();
                let size = bounds(edge).max - bounds(edge).min;
                Ok((size.mm(), cutouts.iter().map(|cutout| bounds(cutout).center().mm()).collect()))
            }
            Outline::Missing { reason } => Err(reason.clone()),
        }
    }

    /// The places of the components, and the tracks.
    fn on_board(&self) -> (Vec<(String, Point)>, Vec<Arc<Track>>) {
        let state = self.board().state();
        let places = state.footprints.iter().map(|footprint| (footprint.reference.clone(), footprint.at));
        (places.collect(), state.board.tracks.clone())
    }
}

#[test]
fn t_elbuild_02_the_outline_follows_its_sketch_and_everything_on_the_board_stays() {
    let mut bench = Bench::new();
    assert_eq!(bench.outline(), Ok(([50.0, 30.0], vec![[5.0, 5.0]])));
    let on_board = bench.on_board();

    let before = Arc::clone(bench.board());
    bench.change(AS_DRAWN, |project| project.parts[0].name = "Lid".into()).unwrap();
    assert!(Arc::ptr_eq(&before, bench.board()), "the sketch is the same");

    let corner = |project: &mut Project, index: usize, to: Point2| {
        let mut points = sketch_of(project).entities.iter_mut().filter_map(|entity| match &mut entity.geometry {
            SketchGeometry::Point { at } => Some(at),
            _ => None,
        });
        *points.nth(index).unwrap() = to;
    };
    bench
        .change(AS_DRAWN, |project| {
            corner(project, 1, [40.0, 0.0]);
            corner(project, 2, [40.0, 30.0]);
        })
        .unwrap();
    assert_eq!(bench.outline(), Ok(([40.0, 30.0], vec![[5.0, 5.0]])), "smaller than what is on it");
    assert_eq!(bench.on_board(), on_board);
    assert_eq!(bench.board().edge().as_ref().unwrap().edge.curves.len(), 4);

    bench.change(AS_DRAWN, |project| corner(project, 4, [8.0, 20.0])).unwrap();
    assert_eq!(bench.outline(), Ok(([40.0, 30.0], vec![[8.0, 20.0]])), "the hole has moved");
    assert_eq!(bench.on_board(), on_board);
}

fn without_a_side(project: &mut Project) {
    sketch_of(project).entities.remove(4);
}

#[test]
fn t_elbuild_03_a_sketch_that_gives_no_outline_any_more_leaves_the_board_without() {
    type Break = fn(&mut Project);
    let broken: SolveSketch<'static> = &|_, _| Err("two dimensions contradict each other".to_owned());
    let cases: [(&str, Break, SolveSketch<'_>, &str); 5] = [
        ("open", without_a_side, AS_DRAWN, "the outline is open at "),
        ("emptied", |project| sketch_of(project).entities.clear(), AS_DRAWN, "the sketch has no closed outline"),
        ("deleted", |project| project.parts[0].features.clear(), AS_DRAWN, "its sketch was deleted"),
        ("without its part", |project| project.parts.clear(), AS_DRAWN, "the part with its sketch was deleted"),
        ("broken", |_| (), broken, "its sketch cannot be built: two dimensions contradict each other"),
    ];
    for (name, change, solve, expected) in cases {
        let mut bench = Bench::new();
        let (outline, on_board) = (bench.outline(), bench.on_board());
        let whole = bench.project.clone();
        bench.change(solve, change).unwrap();
        let reason = bench.outline().unwrap_err();
        assert!(reason.starts_with(expected), "{name}: {reason}");
        assert_eq!(
            bench.board().edge().as_ref().unwrap_err(),
            &format!("the board has no outline: {reason}"),
            "{name}"
        );
        assert_eq!(bench.on_board(), on_board, "{name}");

        bench.change(AS_DRAWN, |project| *project = whole).unwrap();
        assert_eq!(bench.outline(), outline, "{name}: repaired");
    }
}

#[test]
fn a_sketch_without_an_outline_cannot_be_chosen() {
    let mut bench = Bench::new();
    let follows_own = |project: &mut Project| {
        Arc::make_mut(&mut project.boards[0]).outline = BoardOutline::None;
    };
    let follows_sketch = {
        let outline = bench.project.boards[0].outline.clone();
        move |project: &mut Project| Arc::make_mut(&mut project.boards[0]).outline = outline
    };
    bench.change(AS_DRAWN, follows_own).unwrap();
    bench.change(AS_DRAWN, without_a_side).unwrap();
    let refused = bench.change(AS_DRAWN, follows_sketch.clone()).unwrap_err();
    let Refusal::Document(DocError::InvalidArgs { field, reason }) = refused else { panic!("{refused:?}") };
    assert_eq!(field, "outline");
    assert!(reason.starts_with("the outline is open at "), "{reason}");
    assert!(bench.outline().is_err(), "nothing has changed");

    *sketch_of(&mut bench.project) = plate(&CORNERS, [5.0, 5.0]);
    bench.change(AS_DRAWN, follows_sketch).unwrap();
    assert_eq!(bench.outline(), Ok(([50.0, 30.0], vec![[5.0, 5.0]])));
}

#[test]
fn a_sketch_cannot_make_a_board_larger_than_boards_can_be() {
    let mut bench = Bench::new();
    let far = CORNERS.map(|[x, y]| [x + 980.0, y]);
    bench.change(AS_DRAWN, |project| *sketch_of(project) = plate(&far, [990.0, 5.0])).unwrap();
    assert_eq!(bench.outline().unwrap_err(), "the sketch reaches further than 1 m from its origin");
}

#[test]
fn a_round_board_is_round_within_five_micrometres() {
    let mut bench = Bench::new();
    bench
        .change(AS_DRAWN, |project| {
            let sketch = sketch_of(project);
            *sketch = plate(&[], [40.0, 10.0]);
            let SketchGeometry::Circle { radius, .. } = &mut sketch.entities[1].geometry else {
                panic!("it is a circle")
            };
            *radius = 20.0;
        })
        .unwrap();
    let Outline::Closed { edge, .. } = &bench.board().state().outline else { panic!("it is closed") };
    let center = Point::um(40_000, 10_000);
    let middles =
        edge.iter().zip(edge.iter().cycle().skip(1)).map(|(a, b)| Point::nm((a.x + b.x) / 2, (a.y + b.y) / 2));
    for point in edge.iter().copied().chain(middles) {
        let away = center.distance(point);
        assert!((19_994_999.0..=20_000_001.0).contains(&away), "{point:?} is {away} nm away");
    }
}
