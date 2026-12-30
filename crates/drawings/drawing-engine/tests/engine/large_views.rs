//! Which lines the kernel is asked for, and when it may take them from triangles.

use allsmith_doc_model::{DrawingView, InstanceId, Transform, ViewDirection, ViewKind, ViewLines};
use allsmith_kernel_proto::{CurveKind, KernelResponse, ProjectedView, Topology};
use allsmith_sheet_model::ViewOutcome;

use crate::support::*;

const FRONT: ViewDirection = ViewDirection::Front;

/// One instance with one body for each of these, or without a body of its own, as the box of a component.
fn assembly(bodies: &[usize]) -> Model {
    let one = block([40.0, 20.0, 10.0], 3.0).bodies.remove(0);
    let part = |count: &usize| TestPart {
        instance: Some(InstanceId::new()),
        topology: Topology { bodies: vec![one.clone(); *count] },
        transform: Transform::IDENTITY,
    };
    Model { parts: bodies.iter().map(part).collect(), ..Model::default() }
}

/// What is asked for a view of each kind: straight, cut and pulled apart.
fn from_triangles(model: &Model) -> [bool; 3] {
    let views = vec![
        view(1, [0.0, 0.0], base(FRONT)),
        view(2, [0.0, 0.0], section(1, [0.0, 5.0, 0.0], [0.0, -1.0, 0.0])),
        view(3, [0.0, 0.0], exploded(FRONT, 0.5)),
    ];
    let (_, kernel) = render_with(&drawing(views, vec![]), model);
    kernel.views().iter().map(|asked| asked.from_triangles).collect::<Vec<_>>().try_into().unwrap()
}

#[test]
fn t_draw_23_more_than_60_bodies_are_drawn_from_their_triangles() {
    for (bodies, expected) in [
        (vec![1; 60], false),
        (vec![1; 61], true),
        (vec![30, 30], false),
        (vec![30, 31], true),
        ([vec![1], vec![0; 59]].concat(), false),
        ([vec![1], vec![0; 60]].concat(), true),
    ] {
        assert_eq!(from_triangles(&assembly(&bodies)), [expected; 3], "{} parts", bodies.len());
    }
}

/// A turn of an M6 thread is 18.8 mm long and rises by 1 mm.
#[test]
fn t_draw_23_a_real_thread_is_drawn_from_its_triangles() {
    let turn = [6.0, 0.0, 0.0];
    for (what, end, length, expected) in [
        ("one turn of a thread", [6.0, 0.0, 1.0], 18.8, true),
        ("twenty turns", [6.0, 0.0, 20.0], 377.0, true),
        ("a curve that goes once from one side to the other", [-6.0, 0.0, 0.0], 18.8, false),
        ("a closed curve", turn, 18.8, false),
    ] {
        let mut topology = block([40.0, 20.0, 10.0], 3.0);
        let mut edge = line([0.0; 3], [1.0, 0.0, 0.0], ["flank", "root"]);
        (edge.curve, edge.start, edge.end, edge.length) = (CurveKind::Other, turn, end, length);
        topology.bodies[0].edges.push(edge);
        assert_eq!(from_triangles(&Model::part(topology)), [expected; 3], "{what}");
    }
}

#[test]
fn t_draw_23_hidden_and_smooth_lines_are_asked_for_where_they_are_wanted() {
    let model = Model::part(block([40.0, 20.0, 10.0], 3.0));
    for hidden in [false, true] {
        for smooth in [false, true] {
            let mut kernel = FakeKernel::of(&model);
            kernel.answer = Box::new(|asked| {
                let line = |y: f64, is_wanted: bool| if is_wanted { vec![vec![[0.0, y], [10.0, y]]] } else { vec![] };
                Some(Ok(KernelResponse::View(ProjectedView {
                    visible: line(0.0, true),
                    hidden: line(4.0, asked.lines.hidden),
                    smooth: line(2.0, asked.lines.smooth),
                    cut_faces: vec![],
                })))
            });
            let lines = ViewLines { hidden, smooth };
            let shown = |kind: ViewKind| DrawingView { lines, ..view(1, [5.0, 2.0], kind) };
            let drawing = drawing(vec![shown(base(FRONT))], vec![]);
            let sheet = allsmith_drawing_engine::render(&drawing, Default::default(), &model, &kernel).unwrap();
            assert_eq!(kernel.views()[0].lines, lines);
            let ViewOutcome::Drawn { hidden: dashed, smooth: thin, .. } = &sheet.views[0].outcome else {
                panic!("{sheet:?}")
            };
            assert_eq!([dashed.len(), thin.len()], [usize::from(hidden), usize::from(smooth)]);
            if hidden && smooth {
                assert_eq!(*thin, [[[0.0, 2.0], [10.0, 2.0]]], "in the middle of the view");
            }
        }
    }
}
