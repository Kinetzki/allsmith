//! Texts on a page.

use allsmith_electronics_model::{Angle, Horizontal, Length, Point, Vertical};

use super::support::{PROJECT, alone, sheet};

#[test]
fn texts_stay_on_the_page() {
    let text =
        |place: &str, effects: &str| format!("(text \"Two\\nlines\" (at 25.4 50.8 {place}) (effects {effects}))");
    let cases = [
        (text("0", "(font (size 2 2)) (justify left top)"), Angle::ZERO, Horizontal::Left, Vertical::Top),
        (text("90", "(font (size 2 2))"), Angle::from_degrees(90), Horizontal::Center, Vertical::Center),
        // KiCad never writes on the head, and hides nothing on a page.
        (text("180", "(font (size 2 2)) (hide yes)"), Angle::ZERO, Horizontal::Center, Vertical::Center),
        (
            text("270", "(font (size 2 2)) (justify right)"),
            Angle::from_degrees(90),
            Horizontal::Right,
            Vertical::Center,
        ),
    ];
    for (item, angle, horizontal, vertical) in cases {
        let page = &alone(sheet(PROJECT).item(&item)).pages[0];
        let (words, place) = (&page.texts[0].text, page.texts[0].place);
        assert_eq!(
            (words.as_str(), place.at, place.angle),
            ("Two\nlines", Point::um(25_400, 158_750), angle),
            "{item}"
        );
        assert_eq!((place.style.horizontal, place.style.vertical), (horizontal, vertical), "{item}");
        assert_eq!((place.style.size.height, place.hidden), (Length::from_um(2_000), false), "{item}");
    }
}

/// KiCad breaks the lines of such a text by itself.
#[test]
fn texts_in_boxes_break_their_lines() {
    let text = "(text_box \"one two three\" (at 25.4 50.8 0) (size 12 20) (margins 1 1 1 1) (stroke (width -1)) \
                (fill (type none)) (effects (font (size 1.27 1.27)) (justify left top)))";
    let circuit = alone(sheet(PROJECT).item(text));
    let note = &circuit.pages[0].texts[0];
    assert_eq!((note.text.as_str(), note.place.at), ("one two\nthree", Point::um(26_400, 157_750)));
}
