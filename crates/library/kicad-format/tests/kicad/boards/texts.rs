//! Texts on a board, and what stands for the variables in them (A181).

use allsmith_electronics_model::{
    Angle, Horizontal, Layer, LayerText, Length, Patch, Point, Shape, Side, Size, TextPlace, TextStyle, Vertical,
};

use super::support::{Read, board_file, length, mm, read, read_with_settings};

const FRONT: Layer = Layer::Print(Side::Front);
const BACK: Layer = Layer::Print(Side::Back);

fn texts(read: &Read) -> Vec<&LayerText> {
    read.board.texts.iter().map(|item| &item.text).collect()
}

fn font(justify: &str) -> String {
    format!("(effects (font (size 1 1) (thickness 0.15)) (justify {justify}))")
}

#[test]
fn texts_stand_where_they_did() {
    let style = |horizontal, vertical| TextStyle { horizontal, vertical, ..TextStyle::BOARD };
    let centered = style(Horizontal::Center, Vertical::Center);
    let cases = [
        // KiCad names the height of letters before their width.
        (
            "\"A\" (at 110 90 30) (layer \"F.SilkS\") (effects (font (size 2 1.5) (thickness 0.2) (italic yes)))",
            (
                FRONT,
                "A",
                30,
                TextStyle { size: Size::new(length(1.5), length(2.0)), pen: length(0.2), italic: true, ..centered },
            ),
        ),
        (
            &*("\"A\\nB\" (at 110 90) (layer \"F.SilkS\")".to_owned() + &font("left bottom")),
            (FRONT, "A\nB", 0, style(Horizontal::Left, Vertical::Bottom)),
        ),
        // On the back, KiCad mirrors what reads right.
        (
            &("\"A\" (at 110 90 90) (layer \"B.SilkS\")".to_owned() + &font("right top mirror")),
            (BACK, "A", 90, style(Horizontal::Right, Vertical::Top)),
        ),
        // Nothing keeps a text of a board from standing on its head.
        (
            &("\"A\" (at 110 90 180) (layer \"Dwgs.User\")".to_owned() + &font("left")),
            (Layer::Drawings, "A", 180, style(Horizontal::Left, Vertical::Center)),
        ),
        // KiCad hides only texts of footprints.
        (
            "\"A\" (at 110 90) (layer \"F.SilkS\") (effects (font (size 1 1) (thickness 0.15)) (hide yes))",
            (FRONT, "A", 0, centered),
        ),
    ];
    for (text, (layer, words, angle, style)) in cases {
        let read = read(&format!("(gr_text {text})"));
        let place = TextPlace { at: mm(10.0, 10.0), angle: Angle::from_degrees(angle), style, hidden: false };
        assert_eq!(texts(&read), [&LayerText { layer, text: words.to_owned(), place }], "{text}");
        assert_eq!((read.board.drawings.len(), read.left_out.len()), (0, 0), "{text}");
    }
}

/// Ours always read right from their side. One that KiCad shows in a mirror is drawn instead, line by line.
#[test]
fn a_text_that_does_not_read_right_is_drawn() {
    for (layer, name, justify) in [(FRONT, "F.SilkS", "left mirror"), (BACK, "B.SilkS", "left")] {
        let read = read(&format!("(gr_text \"FL\" (at 110 90) (layer \"{name}\") {})", font(justify)));
        assert_eq!((texts(&read), &*read.left_out), (vec![], &[][..]));
        let style = TextStyle { horizontal: Horizontal::Left, ..TextStyle::BOARD };
        let mirror = |point: &Point| if layer == FRONT { Point::nm(-point.x, point.y) } else { *point };
        let expected = style.patches("FL").into_iter().map(|Patch { core, .. }| -> Vec<Point> {
            core.iter().map(|point| mirror(point) + mm(10.0, 10.0)).collect()
        });
        let mut found = Vec::new();
        for drawing in read.board.drawings.iter().map(|item| &item.drawing) {
            assert_eq!((drawing.layer, drawing.width, drawing.filled), (layer, length(0.15), false));
            let Shape::Lines { points } = &drawing.shape else { panic!("{drawing:?}") };
            found.extend(points.windows(2).map(<[Point]>::to_vec));
        }
        assert_eq!(found, expected.collect::<Vec<_>>());
    }
}

#[test]
fn variables_stand_for_what_board_and_project_say() {
    let settings = r#"{"text_variables": {"CLIENT": "Project", "BOTH": "Project", "DEEP": "${CLIENT} ${TITLE}"}}"#;
    let head = "(title_block (title \"Lamp\") (rev \"B\") (comment 1 \"First\"))
        (property \"BOTH\" \"Board\") (property \"ONLY\" \"Board\")";
    let cases = [
        ("${TITLE} ${REVISION}", "Lamp B", false),
        ("${COMMENT1}, not ${COMMENT2}", "First, not ", false),
        ("${BOTH} ${ONLY}", "Project Board", false),
        ("${DEEP}", "Project Lamp", false),
        ("${UNKNOWN} ${TITLE}", "${UNKNOWN} Lamp", true),
        ("${TITLE", "${TITLE", true),
    ];
    for (text, expected, stays_unknown) in cases {
        let board = board_file(&format!("{head} (gr_text \"{text}\" (at 110 90) (layer \"F.SilkS\"))"));
        let read = read_with_settings(&board, Some(settings)).unwrap();
        assert_eq!(read.board.texts[0].text.text, expected, "{text}");
        let is_listed = read.left_out.iter().any(|entry| entry.what == "text variables");
        assert_eq!(is_listed, stays_unknown, "{text}");
    }
}

/// Those that mean the component stay variables, because every copy of the footprint has its own.
#[test]
fn texts_of_footprints_know_the_variables_too() {
    let read = read(
        "(title_block (title \"Lamp\"))
        (footprint \"F\" (at 110 90) (property \"Reference\" \"R1\" (at 0 0) (layer \"F.SilkS\"))
            (fp_text user \"${REFERENCE} ${VALUE} ${TITLE} %R\" (at 0 0) (layer \"F.Fab\")))",
    );
    assert_eq!(read.footprints[0].texts[0].text, "${REFERENCE} ${VALUE} Lamp ${REFERENCE}");
    assert_eq!(read.board.loose[0].reference, "R1");
    assert_eq!(read.summary(), [("title blocks", 1, 2)]);
}

/// Beside reference and value, a footprint can have fields for anything. What is seen of them has to stay.
#[test]
fn visible_fields_are_texts_of_the_footprint() {
    let field = |look: &str| {
        let look = format!("(at 1 -2) (layer \"F.SilkS\") {look} (effects (font (size 1 1) (thickness 0.15)))");
        read(&format!(
            "(property \"BY\" \"Board\") (footprint \"F\" (at 110 90) (property \"Maker\" \"${{BY}}\" {look}))"
        ))
    };
    let read = field("");
    let place = TextPlace { at: mm(1.0, 2.0), angle: Angle::ZERO, style: TextStyle::BOARD, hidden: false };
    assert_eq!(read.footprints[0].texts, [LayerText { layer: FRONT, text: "Board".to_owned(), place }]);
    assert_eq!(read.summary(), [("variables of the board", 1, 2), ("additional fields", 1, 2)]);
    let hidden = field("(hide yes)");
    assert_eq!((hidden.footprints[0].texts.len(), hidden.left_out.len()), (0, 2));
}

#[test]
fn values_know_the_variables_too() {
    let value = |value: &str| {
        let value = format!("(property \"Value\" \"{value}\" (at 0 0) (layer \"F.Fab\"))");
        let read = read(&format!("(property \"OHMS\" \"330\") (footprint \"F\" (at 110 90) {value})"));
        (read.board.loose[0].value.clone(), read.left_out.len())
    };
    assert_eq!(value("${OHMS} Ohm"), ("330 Ohm".to_owned(), 1));
    assert_eq!(value("${UNKNOWN}"), ("${UNKNOWN}".to_owned(), 2));
}

#[test]
fn a_text_in_a_box_keeps_its_border_and_its_lines() {
    let text_box = |contents: &str| {
        read(&format!(
            "(gr_text_box \"one two\" {contents} (margins 0.5 0.5 0.5 0.5) (layer \"F.SilkS\")
            (effects (font (size 1 1) (thickness 0.15)) (justify left top)) (stroke (width 0.2)))"
        ))
    };
    // Room for one of both words.
    let read = text_box("(start 110 90) (end 114 100) (border yes)");
    let [text] = texts(&read)[..] else { panic!("{:?}", read.board.texts) };
    assert_eq!((text.text.as_str(), text.place.at), ("one\ntwo", mm(10.5, 9.5)));
    let [border] = &read.board.drawings[..] else { panic!("{:?}", read.board.drawings) };
    let corners = [(10.0, 0.0), (14.0, 0.0), (14.0, 10.0), (10.0, 10.0)].map(|(x, y)| mm(x, y));
    let Shape::Polygon { points } = &border.drawing.shape else { panic!("{border:?}") };
    assert!(corners.iter().all(|corner| points.contains(corner)) && points.len() == 4, "{points:?}");
    assert_eq!((border.drawing.width, border.drawing.filled), (length(0.2), false));
    assert_eq!(read.left_out, []);

    // Turned by a quarter, with room for both.
    let read = text_box("(pts (xy 110 90) (xy 110 80) (xy 114 80) (xy 114 90)) (angle 90) (border no)");
    let [text] = texts(&read)[..] else { panic!("{:?}", read.board.texts) };
    assert_eq!((text.text.as_str(), text.place.at), ("one two", mm(10.5, 10.5)));
    assert_eq!((text.place.angle, text.place.style.pen), (Angle::from_degrees(90), Length::from_um(150)));
    assert_eq!((read.board.drawings.len(), read.left_out.len()), (0, 0));
}
