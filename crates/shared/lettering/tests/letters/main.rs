use allsmith_lettering::{Area, Font, Letter, Missing, Outline, Piece, Point2};

fn font() -> Font {
    Font::embedded().unwrap()
}

fn letters(text: &str, height: f64) -> Vec<Letter> {
    font().outlines(text, height).unwrap()
}

/// The number of holes in each area, the smallest area first.
fn holes(character: char) -> Vec<usize> {
    letters(&character.to_string(), 10.0)[0].areas.iter().map(|area| area.holes.len()).collect()
}

fn bounds<'a>(areas: impl IntoIterator<Item = &'a Area>) -> [Point2; 2] {
    let points = areas.into_iter().flat_map(|area| area.edge.pieces.iter().map(Piece::to));
    points.fold([[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]], |[low, high], at| {
        [[low[0].min(at[0]), low[1].min(at[1])], [high[0].max(at[0]), high[1].max(at[1])]]
    })
}

#[track_caller]
fn near(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-9 * expected.abs().max(1.0), "{actual} instead of {expected}");
}

#[test]
fn t_letter_01_a_capital_is_as_high_as_asked_and_stands_on_the_line() {
    for height in [1.0, 5.0, 1000.0] {
        let [low, high] = bounds(&letters("H", height)[0].areas);
        near(low[1], 0.0);
        near(high[1], height);
    }
}

#[test]
fn t_letter_01_letters_stand_as_far_apart_as_on_a_drawing() {
    let (font, text) = (font(), "Ä Ø8,5 %");
    let drawn = font.outlines(text, 7.0).unwrap();
    let mut before = String::new();
    for (letter, character) in drawn.iter().zip(text.chars()) {
        assert_eq!(letter.character, character);
        let alone = bounds(&letters(&character.to_string(), 7.0)[0].areas);
        let [low, _] = bounds(&letter.areas);
        if !letter.areas.is_empty() {
            near(low[0], alone[0][0] + font.width(&before, 7.0));
        }
        before.push(character);
    }
}

#[test]
fn t_letter_01_holes_belong_to_the_area_around_them() {
    assert_eq!(holes('B'), [2]);
    assert_eq!(holes('8'), [2]);
    assert_eq!(holes('H'), [0]);
    assert_eq!(holes('i'), [0, 0], "the dot is an area of its own");
    assert_eq!(holes('Ä'), [0, 0, 1]);
    assert_eq!(holes('%'), [0, 1, 1], "a bar and two rings");
    assert_eq!(holes('©'), [0, 1], "a letter in a ring");
}

#[test]
fn t_letter_01_areas_run_counter_clockwise_and_holes_the_other_way() {
    for letter in letters("ABDOPQRabdegopq0468%&@Øöß", 3.0) {
        assert!(!letter.areas.is_empty());
        for area in &letter.areas {
            assert!(area.edge.signed_area() > 0.0, "{}", letter.character);
            assert!(area.holes.iter().all(|hole| hole.signed_area() < 0.0), "{}", letter.character);
            let inside: f64 = area.outlines().map(Outline::signed_area).sum();
            assert!(inside > 0.0, "{} is more than its holes", letter.character);
        }
    }
}

#[test]
fn t_letter_01_pieces_have_a_length_and_close_the_outline() {
    let printable = (' '..='ÿ').filter(|character| !character.is_control());
    for letter in letters(&printable.collect::<String>(), 5.0) {
        for outline in letter.areas.iter().flat_map(Area::outlines) {
            assert!(outline.pieces.len() > 1, "{}", letter.character);
            for (from, piece) in outline.drawn() {
                assert_ne!(from, piece.to(), "{}", letter.character);
            }
            assert_eq!(outline.start(), outline.drawn().last().unwrap().1.to());
        }
    }
}

#[test]
fn t_letter_01_a_rectangle_has_the_area_of_a_rectangle() {
    let bar = &letters("I", 10.0)[0].areas[0];
    let [low, high] = bounds([bar]);
    near(bar.edge.signed_area(), (high[0] - low[0]) * 10.0);
    // A full stop is a square, and four times as large at twice the height.
    let [small, large] = [5.0, 10.0].map(|height| letters(".", height)[0].areas[0].edge.signed_area());
    near(large, 4.0 * small);
}

#[test]
fn t_letter_01_a_space_has_only_a_width() {
    assert_eq!(letters(" ", 5.0)[0].areas, []);
    assert!(font().width(" ", 5.0) > 0.0);
    assert_eq!(letters("", 5.0), []);
}

#[test]
fn t_letter_01_letters_that_the_font_lacks_are_named_once() {
    let missing = font().outlines("A漢字漢\n", 5.0).unwrap_err();
    assert_eq!(missing, Missing(vec!['漢', '字', '\n']));
    assert_eq!(missing.to_string(), "the font has no \"漢\", \"字\", U+000A");
}

#[test]
fn t_letter_01_signs_for_sunk_holes_look_like_their_twins() {
    for (sign, twin) in [("⌴", "⊔"), ("⌵", "∨")] {
        assert_eq!(letters(sign, 5.0)[0].areas, letters(twin, 5.0)[0].areas);
        near(font().width(sign, 5.0), font().width(twin, 5.0));
    }
}

#[test]
fn t_letter_01_a_hundred_letters_are_no_trouble() {
    let text: String = "Ø8,5 ±0,1 ".repeat(10);
    let drawn = letters(&text, 1000.0);
    assert_eq!(drawn.len(), 100);
    let [_, high] = bounds(drawn.iter().flat_map(|letter| &letter.areas));
    assert!(high[0] < font().width(&text, 1000.0));
}
