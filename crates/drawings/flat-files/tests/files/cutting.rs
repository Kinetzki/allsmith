use allsmith_flat_files::{Curve, CutOut, NotCut, Unit, cutting, read};

use crate::curves::{arc, assert_same, circle, line};

/// A slot of 40 × 10 mm around the origin.
fn slot() -> Vec<Curve> {
    vec![
        line([-15.0, -5.0], [15.0, -5.0]),
        arc([15.0, 0.0], [15.0, -5.0], [15.0, 5.0]),
        line([15.0, 5.0], [-15.0, 5.0]),
        arc([-15.0, 0.0], [-15.0, 5.0], [-15.0, -5.0]),
    ]
}

fn triangle() -> Vec<Curve> {
    let corners = [[-3.0, -2.0], [3.0, -2.0], [0.123456, 3.0]];
    vec![line(corners[0], corners[1]), line(corners[1], corners[2]), line(corners[2], corners[0])]
}

/// Codes and values.
fn tags(bytes: &[u8]) -> Vec<(&str, &str)> {
    let lines: Vec<&str> = std::str::from_utf8(bytes).unwrap().lines().collect();
    lines.as_chunks().0.iter().map(|[code, value]| (*code, *value)).collect()
}

#[test]
fn t_flatfile_01_a_cutting_file_that_is_read_again_has_the_same_curves() {
    let (hole, triangle) = (circle([10.0, 0.0], 2.55), triangle());
    let CutOut { file, corners } = cutting(&[slot(), vec![hole], triangle.clone()]).unwrap();
    let read = read(&file, None).unwrap();
    assert_eq!((read.unit, read.names_unit, read.joined), (Unit::Millimetre, true, 0));
    assert_eq!(read.left_out, []);
    assert_same(&read.curves, &[slot(), triangle, vec![hole]].concat());
    assert_eq!((read.corners, corners), ([[-20.0, -5.0], [20.0, 5.0]], read.corners));
}

#[test]
fn t_flatfile_01_there_is_nothing_but_outlines_on_one_layer() {
    let CutOut { file, .. } = cutting(&[slot(), vec![circle([10.0, 0.0], 2.55)]]).unwrap();
    let tags = tags(&file);
    let after = |variable| tags[tags.iter().position(|tag| *tag == ("9", variable)).unwrap() + 1];
    assert_eq!((after("$ACADVER"), after("$INSUNITS")), (("1", "AC1015"), ("70", "4")));
    assert_eq!((after("$EXTMIN"), after("$EXTMAX")), (("10", "-20.0"), ("10", "20.0")));
    let entities = &tags[tags.iter().position(|tag| *tag == ("2", "ENTITIES")).unwrap()..];
    let entities = &entities[..entities.iter().position(|tag| *tag == ("0", "ENDSEC")).unwrap()];
    let values = |code| entities.iter().filter(|tag| tag.0 == code).map(|tag| tag.1).collect::<Vec<_>>();
    assert_eq!(values("0"), ["LWPOLYLINE", "CIRCLE"]);
    assert_eq!(values("8"), ["CUT", "CUT"]);
    // Four corners, closed, and two half circles.
    assert_eq!((values("90"), values("70"), values("42")), (vec!["4"], vec!["1"], vec!["1.0", "1.0"]));
    assert_eq!(values("40"), ["2.55"]);
}

#[test]
fn t_flatfile_01_the_curves_of_an_outline_may_run_in_either_direction() {
    let turned = |curve: &Curve| match *curve {
        Curve::Line { start, end } => line(end, start),
        other => other,
    };
    let expected = read(&cutting(&[slot()]).unwrap().file, None).unwrap().curves;
    for turn in 0..16 {
        let curves = slot().into_iter().enumerate();
        let some_turned = curves.map(|(index, curve)| if turn >> index & 1 == 1 { turned(&curve) } else { curve });
        let mut found = read(&cutting(&[some_turned.collect()]).unwrap().file, None).unwrap().curves;
        if matches!((found[0], expected[0]), (Curve::Line { start: a, .. }, Curve::Line { start: b, .. }) if a != b) {
            found = found.iter().map(turned).collect();
        }
        assert_same(&found, &expected);
    }
}

/// Arcs run counter-clockwise, so one that bends inwards runs against its outline.
#[test]
fn t_flatfile_01_an_arc_may_bend_inwards() {
    let notched = [
        line([0.0, 0.0], [20.0, 0.0]),
        line([20.0, 0.0], [20.0, 10.0]),
        line([20.0, 10.0], [13.0, 10.0]),
        arc([10.0, 10.0], [7.0, 10.0], [13.0, 10.0]),
        line([7.0, 10.0], [0.0, 10.0]),
        line([0.0, 10.0], [0.0, 0.0]),
    ];
    let read = read(&cutting(&[notched.to_vec()]).unwrap().file, None).unwrap();
    assert_same(&read.curves, &notched);
}

#[test]
fn t_flatfile_01_an_open_outline_is_refused_with_its_place() {
    let mut open = slot();
    open.pop();
    assert_eq!(cutting(&[triangle(), open]), Err(NotCut::Open { at: [-15.0, 5.0] }));
    let gap = [line([0.0, 0.0], [5.0, 0.0]), line([5.0, 0.05], [0.0, 5.0]), line([0.0, 5.0], [0.0, 0.0])];
    let error = cutting(&[gap.to_vec()]).unwrap_err();
    assert_eq!(error, NotCut::Open { at: [5.0, 0.0] });
    assert_eq!(error.to_string(), "the outline is open at (5.000, 0.000)");
    for alone in [line([1.0, 2.0], [5.0, 0.0]), arc([0.0, 0.0], [5.0, 0.0], [0.0, 5.0])] {
        assert!(matches!(cutting(&[vec![alone]]), Err(NotCut::Open { .. })), "{alone:?}");
    }
}

/// As the kernel leaves them, where a shape was not made exactly.
#[test]
fn t_flatfile_01_ends_that_nearly_meet_are_one_corner() {
    let outline = [line([0.0, 0.0], [5.0, 0.0]), line([5.0, 0.01], [0.0, 5.0]), line([0.01, 5.0], [0.0, 0.0])];
    let read = read(&cutting(&[outline.to_vec()]).unwrap().file, None).unwrap();
    assert_eq!((read.curves.len(), read.joined), (3, 0));
    let ends = |curve: &Curve| match *curve {
        Curve::Line { start, end } => (start, end),
        _ => panic!("{curve:?}"),
    };
    assert_eq!(ends(&read.curves[0]).1, ends(&read.curves[1]).0);
    assert_eq!(ends(&read.curves[2]).1, ends(&read.curves[0]).0);
}

#[test]
fn t_flatfile_01_nothing_is_refused() {
    assert_eq!(cutting(&[]), Err(NotCut::Nothing));
    assert_eq!(cutting(&[Vec::new()]), Err(NotCut::Nothing));
}
