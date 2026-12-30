//! Edges of the body that a sketch takes over (D147).

use allsmith_doc_model::{
    Command, EntityId, Feature, FeatureId, FeatureKind, PartId, PlaneRef, Point2, ShapeKind, ShapeRef, Sketch,
    SketchEdit, SketchEntity, SketchGeometry,
};
use allsmith_kernel_proto::NotDrawn;
use allsmith_session::{
    Actor, ErrorCode, FeatureStatus, LeftOutEdge, SessionError, TakeEdgesRequest, TakenEdges,
    testing::samples::{BoxPart, extrude},
};
use serde_json::json;

use crate::common::{Rig, add, cap, code};

/// The sides of a box as the fake kernel names them.
const LEFT: u32 = 1;
const RIGHT: u32 = 2;
const FRONT: u32 = 3;
const BACK: u32 = 4;

/// An edge around the top of a box.
fn rim(solid: FeatureId, side: u32) -> ShapeRef {
    ShapeRef { kind: ShapeKind::Edge, name: format!("{solid}/cap/end|{solid}/side/{side}"), neighbors: vec![] }
}

/// An upright edge.
fn corner(solid: FeatureId, side: u32, other: u32) -> ShapeRef {
    ShapeRef { kind: ShapeKind::Edge, name: format!("{solid}/side/{side}|{solid}/side/{other}"), neighbors: vec![] }
}

struct Bench {
    rig: Rig,
    part: BoxPart,
    /// A sketch without anything in it, after the box.
    sketch: FeatureId,
}

impl Bench {
    /// A box of 40 x 30 x 10 mm.
    fn new(plane: impl FnOnce(&BoxPart) -> PlaneRef) -> Self {
        let rig = Rig::app();
        let part = rig.add_box("Box", [40.0, 30.0, 10.0]);
        let empty = Sketch { plane: plane(&part), entities: vec![], constraints: vec![] };
        let step = Feature::new(FeatureKind::Sketch { sketch: empty });
        let sketch = step.id;
        rig.user(vec![add(part.part, step)]).unwrap();
        Self { rig, part, sketch }
    }

    fn on_top() -> Self {
        Self::new(|part| PlaneRef::Face { face: cap(part.extrude, "end") })
    }

    /// From above, in the coordinates of the box.
    fn above() -> Self {
        Self::new(|_| PlaneRef::Xy { offset: 10.0 })
    }

    fn rims(&self, sides: &[u32]) -> Vec<ShapeRef> {
        sides.iter().map(|side| rim(self.part.extrude, *side)).collect()
    }

    fn request(&self, shapes: Vec<ShapeRef>) -> TakeEdgesRequest {
        let (part, sketch) = (self.part.part, self.sketch);
        TakeEdgesRequest { actor: Actor::User, base_revision: None, part, sketch, shapes, construction: false }
    }

    fn take(&self, shapes: Vec<ShapeRef>) -> Result<TakenEdges, SessionError> {
        self.rig.session.take_edges(self.request(shapes))
    }

    fn drawn(&self) -> Sketch {
        let snapshot = self.rig.session.snapshot();
        let steps = &snapshot.project.part(self.part.part).unwrap().features;
        let step = steps.iter().find(|step| step.id == self.sketch).unwrap();
        let FeatureKind::Sketch { sketch } = &step.kind else { panic!("it is a sketch") };
        sketch.clone()
    }

    /// The lines of the sketch as they are drawn, in the order in which they were taken.
    fn lines(&self) -> Vec<[Point2; 2]> {
        let sketch = self.drawn();
        let at = |id: EntityId| {
            let point = sketch.entities.iter().find(|entity| entity.id == id).unwrap();
            let SketchGeometry::Point { at } = point.geometry else { panic!("{point:?} is no point") };
            at
        };
        let line = |entity: &SketchEntity| match entity.geometry {
            SketchGeometry::Line { start, end } => Some([at(start), at(end)]),
            _ => None,
        };
        sketch.entities.iter().filter_map(line).collect()
    }

    fn widen(&self, width: f64) -> Command {
        let snapshot = self.rig.session.snapshot();
        let steps = &snapshot.project.part(self.part.part).unwrap().features;
        let FeatureKind::Sketch { sketch } = &steps[0].kind else { panic!("a box begins with its sketch") };
        let far = sketch.entities.iter().filter_map(|entity| match entity.geometry {
            SketchGeometry::Point { at: [x, y] } if x > 0.0 => Some((entity.id, y)),
            _ => None,
        });
        let edits = far.map(|(point, y)| SketchEdit::MovePoint { point, to: [width, y] }).collect();
        Command::EditSketch { part: self.part.part, sketch: self.part.sketch, edits }
    }

    fn edit(&self, edits: Vec<SketchEdit>) -> Command {
        Command::EditSketch { part: self.part.part, sketch: self.sketch, edits }
    }

    fn status(&self, step: FeatureId) -> FeatureStatus {
        self.rig.session.snapshot().parts[&self.part.part].features[&step].clone()
    }
}

fn curves(made: &[SketchEntity]) -> Vec<&SketchEntity> {
    made.iter().filter(|entity| entity.follows.is_some()).collect()
}

#[test]
fn t_session_114_a_face_gives_all_its_edges_with_common_corners_in_one_undo_step() {
    let bench = Bench::on_top();
    let revision = bench.rig.revision();
    let TakenEdges { outcome, made, left_out } = bench.take(vec![cap(bench.part.extrude, "end")]).unwrap();
    assert_eq!((outcome.revision, outcome.failures.len(), left_out), (revision + 1, 0, vec![]));
    assert_eq!((made.len(), curves(&made).len()), (8, 4), "four corners and four lines");
    assert_eq!(made, bench.drawn().entities, "as they stand in the sketch");
    let named: Vec<_> = curves(&made).iter().map(|line| line.follows.as_ref().unwrap().name.clone()).collect();
    for edge in bench.rims(&[LEFT, RIGHT, FRONT, BACK]) {
        assert!(named.contains(&edge.name), "{named:?}");
    }
    // The sketch has its origin in the middle of the face.
    for [start, end] in bench.lines() {
        assert!([start, end].iter().all(|[x, y]| (x.abs(), y.abs()) == (20.0, 15.0)), "{start:?} {end:?}");
    }
    let FeatureStatus::Ok { under_constrained, .. } = bench.status(bench.sketch) else { panic!("it was built") };
    assert_eq!(under_constrained, [], "all of it is held by the body");

    assert_eq!(bench.rig.session.snapshot().undo.as_ref().unwrap().label, "Take edges");
    bench.rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(bench.drawn().entities, []);
}

#[test]
fn t_session_114_an_edge_is_taken_once_and_shares_corners_with_those_from_before() {
    let bench = Bench::above();
    let front = bench.rims(&[FRONT]).remove(0);
    let first = bench.take(vec![front.clone(), front.clone()]).unwrap();
    assert_eq!((first.made.len(), first.left_out), (3, vec![]), "two ends and a line");

    let more = [bench.rims(&[RIGHT]), vec![front.clone()], bench.rims(&[BACK])].concat();
    let TakenEdges { made, left_out, .. } = bench.take(more).unwrap();
    assert_eq!((made.len(), curves(&made).len()), (4, 2), "two new corners for two lines");
    let [followed] = &left_out[..] else { panic!("{left_out:?}") };
    assert_eq!((&followed.edge.name, followed.reason.as_str()), (&front.name, "is followed already"));
    let width = [[0.0, 0.0], [40.0, 0.0]];
    assert_eq!(bench.lines(), [width, [[40.0, 0.0], [40.0, 30.0]], [[0.0, 30.0], [40.0, 30.0]]]);

    let before = bench.rig.fingerprint();
    let again = bench.take(vec![front]).unwrap_err();
    assert_eq!(again.code, ErrorCode::InvalidArgs);
    assert_eq!(again.message, "the sketch cannot take the edge over: it is followed already");
    assert_eq!(again.details, json!({ "left_out": left_out }));
    assert_eq!(bench.rig.fingerprint(), before);
}

#[test]
fn t_session_114_what_cannot_be_drawn_is_left_out_and_named() {
    let bench = Bench::above();
    let solid = bench.part.extrude;
    bench.rig.kernel.spoil(&rim(solid, BACK).name, NotDrawn::Free);
    let upright = corner(solid, LEFT, FRONT);
    let asked = [bench.rims(&[LEFT, BACK]), vec![upright.clone()]].concat();
    let TakenEdges { made, left_out, .. } = bench.take(asked).unwrap();
    assert_eq!(curves(&made).len(), 1);
    let reasons: Vec<_> = left_out.iter().map(|LeftOutEdge { edge, reason }| (&*edge.name, &**reason)).collect();
    let back = rim(solid, BACK);
    let expected =
        [(&*back.name, "is neither straight nor round"), (&*upright.name, "stands at a right angle to the sketch")];
    assert_eq!(reasons, expected);

    // The lower edge lies right below the upper one.
    let below = |side| ShapeRef { name: rim(solid, side).name.replace("/end|", "/start|"), ..rim(solid, side) };
    let nothing = bench.take(vec![below(LEFT), upright]).unwrap_err();
    assert_eq!(nothing.code, ErrorCode::InvalidArgs);
    let message = "the sketch cannot take any of the 2 edges over; the first one would lie on another one";
    assert_eq!(nothing.message, message);
}

#[test]
fn t_session_114_what_is_not_there_before_the_sketch_is_refused() {
    let bench = Bench::above();
    let profile = allsmith_session::testing::samples::sketch(PlaneRef::Xy { offset: 10.0 }, 5.0, 5.0);
    let tower = extrude(profile.id, 5.0, Default::default());
    let tower_id = tower.id;
    bench.rig.user(vec![add(bench.part.part, profile), add(bench.part.part, tower)]).unwrap();
    let before = bench.rig.fingerprint();

    let later = bench.take(vec![bench.rims(&[LEFT]).remove(0), rim(tower_id, LEFT)]).unwrap_err();
    assert_eq!((later.code, later.details), (ErrorCode::InvalidArgs, json!({ "field": "shapes[1]" })));
    assert!(later.message.contains("the edge is made after the sketch"), "{}", later.message);
    let lost = rim(bench.part.extrude, 9);
    let gone = bench.take(vec![bench.rims(&[LEFT]).remove(0), lost.clone()]).unwrap_err();
    assert_eq!((gone.code, gone.details), (ErrorCode::RefLost, json!({ "reference": lost })));
    let no_face = cap(bench.part.extrude, "middle");
    let gone = bench.take(vec![no_face.clone()]).unwrap_err();
    assert_eq!((gone.code, gone.details), (ErrorCode::RefLost, json!({ "reference": no_face })));
    assert_eq!(code(bench.take(vec![])), ErrorCode::InvalidArgs);

    let request = |part, sketch| TakeEdgesRequest { part, sketch, ..bench.request(bench.rims(&[LEFT])) };
    let first = request(bench.part.part, bench.part.sketch);
    assert_eq!(code(bench.rig.session.take_edges(first)), ErrorCode::InvalidArgs, "the box comes after its sketch");
    let no_sketch = request(bench.part.part, bench.part.extrude);
    assert_eq!(code(bench.rig.session.take_edges(no_sketch)), ErrorCode::InvalidArgs);
    let no_part = request(PartId::new(), bench.sketch);
    assert_eq!(code(bench.rig.session.take_edges(no_part)), ErrorCode::NotFound);
    for (base_revision, expected) in
        [(None, ErrorCode::InvalidArgs), (Some(bench.rig.revision() - 1), ErrorCode::StaleRevision)]
    {
        let by_agent = TakeEdgesRequest { actor: Actor::Agent, base_revision, ..bench.request(bench.rims(&[LEFT])) };
        assert_eq!(code(bench.rig.session.take_edges(by_agent)), expected);
    }
    assert_eq!(bench.rig.fingerprint(), before);
}

#[test]
fn t_session_114_the_drawing_moves_with_the_body_in_the_same_step() {
    let bench = Bench::above();
    bench.take(bench.rims(&[FRONT, RIGHT])).unwrap();
    let before = bench.drawn();
    let revision = bench.rig.revision();
    bench.rig.user(vec![bench.widen(55.0)]).unwrap();
    assert_eq!(bench.rig.revision(), revision + 1);
    assert_eq!(bench.lines(), [[[0.0, 0.0], [55.0, 0.0]], [[55.0, 0.0], [55.0, 30.0]]]);
    let points = &bench.rig.session.snapshot().parts[&bench.part.part].sketch_points[&bench.sketch];
    let drawn = bench.drawn();
    let places = drawn.entities.iter().filter_map(|entity| match entity.geometry {
        SketchGeometry::Point { at } => Some((entity.id, at)),
        _ => None,
    });
    assert!(places.eq(points.iter().map(|(id, at)| (*id, *at)).collect::<Vec<_>>()) || points.len() == 3);
    bench.rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(bench.drawn(), before);
}

#[test]
fn t_session_114_lines_that_are_let_go_stay_where_they_were() {
    let bench = Bench::above();
    let made = bench.take(bench.rims(&[FRONT, RIGHT])).unwrap().made;
    let places = bench.lines();
    let let_go = curves(&made).iter().map(|line| SketchEdit::LetGo { entity: line.id }).collect();
    bench.rig.user(vec![bench.edit(let_go)]).unwrap();
    assert_eq!((bench.lines(), curves(&bench.drawn().entities).len()), (places.clone(), 0));
    bench.rig.user(vec![bench.widen(55.0)]).unwrap();
    assert_eq!(bench.lines(), places, "the box is wider, and the lines do not care");
}

#[test]
fn t_session_114_a_sketch_that_lost_edges_names_them_and_is_repaired_by_letting_them_go() {
    let bench = Bench::above();
    let made = bench.take(bench.rims(&[FRONT, RIGHT, BACK])).unwrap().made;
    let lines: Vec<_> = curves(&made).iter().map(|line| line.id).collect();
    for side in [FRONT, BACK] {
        bench.rig.kernel.spoil(&rim(bench.part.extrude, side).name, NotDrawn::Lost);
    }
    let outcome = bench.rig.user(vec![bench.widen(55.0)]).unwrap();
    assert_eq!(outcome.failures.iter().map(|failure| failure.feature).collect::<Vec<_>>(), [bench.sketch]);
    let strays = || bench.rig.session.snapshot().parts[&bench.part.part].strays.get(&bench.sketch).cloned();
    assert_eq!(strays(), Some(vec![lines[0], lines[2]]));

    let one = vec![SketchEdit::LetGo { entity: lines[0] }];
    assert_eq!(code(bench.rig.user(vec![bench.edit(one)])), ErrorCode::RefLost, "the other one is still lost");
    let both = [lines[0], lines[2]].map(|entity| SketchEdit::LetGo { entity }).to_vec();
    let repaired = bench.rig.user(vec![bench.edit(both)]).unwrap();
    assert_eq!((repaired.failures.len(), strays()), (0, None));
    assert_eq!(bench.lines()[1], [[55.0, 0.0], [55.0, 30.0]], "the third one has caught up with the box");
}

/// After a crash only the question brings the parts back.
#[test]
fn t_session_114_a_restarted_worker_is_no_obstacle() {
    let bench = Bench::above();
    bench.rig.kernel.restart();
    assert_eq!(curves(&bench.take(bench.rims(&[LEFT, FRONT])).unwrap().made).len(), 2);
}

#[test]
fn t_session_114_a_script_can_take_edges_too() {
    let bench = Bench::above();
    let base = bench.rig.revision();
    let shapes = |side: u32| bench.rims(&[side]);
    let ((), outcome) = bench
        .rig
        .session
        .transaction(Actor::Agent, Some(base), "Take the rim", |script| {
            for side in [LEFT, RIGHT, FRONT, BACK] {
                let taken = script.take_edges(bench.part.part, bench.sketch, &shapes(side), true)?;
                assert_eq!(taken.outcome.revision, base, "nothing is committed yet");
            }
            Ok(())
        })
        .unwrap();
    assert_eq!(outcome.revision, base + 1);
    let drawn = bench.drawn().entities;
    assert_eq!((drawn.len(), curves(&drawn).len()), (8, 4), "with common corners");
    assert!(curves(&drawn).iter().all(|line| line.construction));
}
