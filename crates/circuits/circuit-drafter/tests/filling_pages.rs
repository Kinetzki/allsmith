//! New components go to a page with room.

mod common;

use std::sync::Arc;

use allsmith_circuit_drafter::NewComponent;
use allsmith_doc_model::Command;
use allsmith_electronics_model::*;

use common::*;

/// Wires over the whole page, so close that nothing fits between them.
fn fill(page: &mut Page) {
    page.wires.extend((0..42).map(|row| wire((0, 5_000 * row), (297_000, 5_000 * row))));
}

#[test]
fn t_draft_02_without_room_a_component_comes_on_a_new_page() {
    let mut bench = Bench::empty();
    let size = Size::new(Length::from_um(297_000), Length::from_um(210_000));
    fill(bench.page());
    let commands = bench.change(&[resistors(2)]);
    let [first, second] = &bench.circuit().pages[..] else { panic!("one page is added") };
    assert_eq!((second.name.as_str(), second.size), ("Page 2", size));
    assert_eq!(["R1", "R2"].map(|name| bench.component(name).units[0].page), [second.id; 2]);
    assert_in_order(&bench, &references("R", 2), "on a new page");
    let edits = commands.iter().find_map(|command| match command {
        Command::EditCircuit { edits, .. } => Some(edits),
        _ => None,
    });
    assert!(matches!(&edits.unwrap()[..], [CircuitEdit::AddPage { .. }, CircuitEdit::AddComponent { .. }, ..]));

    let (first, second) = (first.id, second.id);
    bench.change(&[resistors(3)]);
    assert_eq!(bench.circuit().pages.len(), 2, "the second page still has room");
    assert_eq!(bench.component("R5").units[0].page, second);
    let wish = |page| add([NewComponent { page: Some(page), ..part("Device:C") }]);
    bench.change(&[wish(first), wish(second)]);
    assert_eq!(
        ["C1", "C2"].map(|name| bench.component(name).units[0].page),
        [second; 2],
        "a wish finds no room either"
    );
}

#[test]
fn t_draft_02_pages_fill_up_one_after_the_other() {
    let mut bench = Bench::empty();
    let small = Size::new(Length::from_um(150_000), Length::from_um(100_000));
    let mut last = Page::new(PageId::new(), "Page 3");
    last.size = small;
    let circuit = Arc::make_mut(&mut bench.project.circuits[0]);
    circuit.pages.push(Arc::new(last));
    bench.change(&[resistors(300)]);
    assert_in_order(&bench, &references("R", 300), "several pages");
    let pages = &bench.circuit().pages;
    let shown: Vec<_> = pages.iter().map(|page| (page.name.as_str(), page.size == small)).collect();
    // Six rows of 27 fit on A4, and two of 12 on the small ones. A new page takes the first number that is free.
    let new = (4..=8).map(|number| (format!("Page {number}"), true)).collect::<Vec<_>>();
    let new = new.iter().map(|(name, is_small)| (name.as_str(), *is_small));
    assert_eq!(shown, [("Page 1", false), ("Page 3", true)].into_iter().chain(new).collect::<Vec<_>>());
    let index = |reference: &str| pages.iter().position(|page| page.id == bench.component(reference).units[0].page);
    let expected = [("R1", 0), ("R162", 0), ("R163", 1), ("R186", 1), ("R187", 2), ("R300", 6)];
    assert_eq!(expected.map(|(reference, _)| index(reference)), expected.map(|(_, page)| Some(page)));
}

#[test]
fn a_wish_for_a_page_comes_first() {
    let mut bench = Bench::empty();
    let circuit = Arc::make_mut(&mut bench.project.circuits[0]);
    let second = PageId::new();
    circuit.pages.push(Arc::new(Page::new(second, "Sensors")));
    let first = circuit.pages[0].id;
    let on = |page, at| NewComponent { page, at, ..part("Device:R") };
    let place = Point::um(50_800, 50_800);
    bench.change(&[add([
        on(Some(second), None),
        on(Some(second), Some(place)),
        on(None, None),
        on(None, Some(place)),
    ])]);
    let pages = references("R", 4).iter().map(|name| bench.component(name).units[0].page).collect::<Vec<_>>();
    assert_eq!(pages, [second, second, first, first]);
    assert_eq!(bench.circuit().pages.len(), 2);
}

#[test]
fn what_is_larger_than_a_page_gets_one_for_itself() {
    let mut bench = Bench::empty();
    let mut large = testing::controller();
    (large.name, large.source) = ("Large".into(), Some(LibraryRef::new("Device", "Large")));
    let corner = Point::um(200_660, 200_660);
    large.units[0].drawings[0].shape = Shape::Rectangle { from: -corner, to: corner };
    bench.library.symbols.push(large);
    bench.change(&[add([part("Device:Large"), part("Device:Large"), part("Device:R")])]);
    let pages: Vec<_> = bench.circuit().pages.iter().map(|page| page.id).collect();
    assert_eq!(["U1", "U2", "R1"].map(|name| bench.component(name).units[0].page), [pages[0], pages[1], pages[2]]);
    assert_eq!(pages.len(), 3);
}
