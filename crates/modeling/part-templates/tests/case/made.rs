//! A case in a project, whose numbers can be changed there.

use allsmith_doc_model::*;
use allsmith_part_templates::{BoardShape, CaseChoices, case};
use allsmith_sketch_outline::{
    Loop, Region, Segment, SegmentKind,
    points::{distance, dot, length, moved, way},
    profile,
};
use allsmith_sketch_solver::solve;

pub struct Made {
    project: Project,
    pub case: PartId,
    pub lid: PartId,
}

impl Made {
    pub fn of(board: &BoardShape, choices: &CaseChoices) -> Self {
        let parts = case(board, choices, "case").unwrap_or_else(|error| panic!("{error}"));
        let mut made = Self { project: Project::new("Cases"), case: PartId::new(), lid: PartId::new() };
        made.run(Command::EditNumbers { edits: parts.numbers });
        for (part, name, features) in [(made.case, "Case", parts.case), (made.lid, "Lid", parts.lid)] {
            made.run(Command::AddPart { id: part, name: name.to_owned() });
            for feature in features {
                made.run(Command::AddFeature { part, feature, after: None });
            }
        }
        made
    }

    fn run(&mut self, command: Command) {
        self.project = apply(&self.project, &command).unwrap_or_else(|error| panic!("{error} in {command:?}"));
    }

    pub fn set(&mut self, name: &str, formula: &str) {
        let edit = NumberEdit::Set { name: name.to_owned(), formula: formula.to_owned(), note: None };
        self.run(Command::EditNumbers { edits: vec![edit] });
    }

    pub fn number(&self, name: &str) -> Option<f64> {
        self.project.numbers.iter().find(|number| number.name == name).map(|number| number.value)
    }

    pub fn steps(&self, part: PartId) -> &[Feature] {
        &self.project.parts.iter().find(|known| known.id == part).unwrap().features
    }

    pub fn names(&self, part: PartId) -> Vec<&str> {
        let is_outline = |step: &&Feature| matches!(step.kind, FeatureKind::Sketch { .. });
        self.steps(part).iter().filter(|step| !is_outline(step)).map(|step| step.name.as_str()).collect()
    }

    fn step(&self, part: PartId, name: &str) -> &FeatureKind {
        &self.steps(part).iter().find(|step| step.name == name).unwrap_or_else(|| panic!("no step {name}")).kind
    }

    pub fn sketches(&self) -> impl Iterator<Item = (&str, &Sketch)> {
        [self.case, self.lid].into_iter().flat_map(|part| self.steps(part)).filter_map(|step| match &step.kind {
            FeatureKind::Sketch { sketch } => Some((step.name.as_str(), sketch)),
            _ => None,
        })
    }

    /// The area of a step where the solver puts it.
    pub fn area(&self, part: PartId, name: &str) -> Region {
        let FeatureKind::Sketch { sketch } = self.step(part, &format!("{name} outline")) else { panic!("{name}") };
        let mut areas = profile(&settled(sketch)).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(areas.len(), 1, "{name}");
        areas.remove(0)
    }

    /// From where to where a step goes, to a millionth.
    pub fn heights(&self, part: PartId, name: &str) -> [f64; 2] {
        let FeatureKind::Sketch { sketch } = self.step(part, &format!("{name} outline")) else { panic!("{name}") };
        let PlaneRef::Xy { offset } = sketch.plane else { panic!("{name}") };
        let heights = match self.step(part, name) {
            FeatureKind::Extrude { until: Some(ExtrudeEnd::ThroughAll), .. } => [offset, f64::INFINITY],
            FeatureKind::Extrude { distance, direction: ExtrudeDirection::Normal, .. } => [offset, offset + distance],
            FeatureKind::Extrude { distance, .. } => [offset - distance, offset],
            FeatureKind::Hole { depth: HoleDepth::Blind { depth }, .. } => [offset - depth, offset],
            FeatureKind::Hole { .. } => [f64::NEG_INFINITY, offset],
            other => panic!("{other:?}"),
        };
        heights.map(|height| (height * 1e6).round() / 1e6)
    }
}

/// The sketch with everything where its rules want it.
pub fn settled(sketch: &Sketch) -> Sketch {
    let solved = solve(sketch, &[]).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(solved.under_constrained, []);
    let mut settled = sketch.clone();
    for entity in &mut settled.entities {
        match &mut entity.geometry {
            SketchGeometry::Point { at } => *at = solved.points[&entity.id],
            SketchGeometry::Circle { radius, .. } => *radius = solved.circle_radii[&entity.id],
            _ => {}
        }
    }
    settled
}

/// The least and the largest distance of an outline from another one.
pub fn distances(from: &Loop, to: &Loop) -> [f64; 2] {
    let away = |place: Point2| to.segments().map(|segment| away(segment, place)).fold(f64::INFINITY, f64::min);
    let all: Vec<f64> = from.segments().flat_map(places).map(away).collect();
    [all.iter().copied().fold(f64::INFINITY, f64::min), all.iter().copied().fold(0.0, f64::max)]
}

fn away(segment: &Segment, place: Point2) -> f64 {
    if segment.kind == SegmentKind::Line {
        let along = way(segment.start, segment.end);
        let share = dot(way(segment.start, place), along) / dot(along, along);
        return distance(moved(segment.start, along, share.clamp(0.0, 1.0)), place);
    }
    let (to_place, to_middle) = (way(segment.center, place), way(segment.center, segment.middle()));
    let turned = (dot(to_place, to_middle) / (length(to_place) * segment.radius)).clamp(-1.0, 1.0).acos();
    if turned * segment.radius <= segment.length() / 2.0 + 1e-9 {
        return (length(to_place) - segment.radius).abs();
    }
    distance(segment.start, place).min(distance(segment.end, place))
}

/// 16 places on a curve, with its start.
fn places(segment: &Segment) -> Vec<Point2> {
    fn split(segment: &Segment, times: u32) -> Vec<Point2> {
        if times == 0 {
            return vec![segment.start];
        }
        let middle = segment.middle();
        let kind = if segment.kind == SegmentKind::Line { SegmentKind::Line } else { SegmentKind::Arc };
        let halves = [(segment.start, middle), (middle, segment.end)];
        halves
            .iter()
            .flat_map(|(start, end)| split(&Segment { kind, start: *start, end: *end, ..*segment }, times - 1))
            .collect()
    }
    split(segment, 4)
}
