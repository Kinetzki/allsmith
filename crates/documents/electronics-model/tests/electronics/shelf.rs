use std::sync::Arc;

use allsmith_electronics_model::{testing::Sample, *};

fn names<T>(items: &[Arc<T>], name: fn(&T) -> &str) -> Vec<String> {
    items.iter().map(|item| name(item).to_owned()).collect()
}

#[test]
fn t_session_32_the_same_content_is_copied_once_and_another_gets_a_number() {
    let sample = Sample::new();
    let mut shelf = Shelf::new(sample.catalog());
    let known = Arc::clone(sample.symbol("R"));
    let from_elsewhere = |change: fn(&mut Symbol)| {
        let mut symbol = Symbol { id: SymbolId::new(), ..Symbol::clone(&known) };
        change(&mut symbol);
        symbol
    };
    assert_eq!(shelf.take_symbol(from_elsewhere(|_| ())).id, known.id);
    assert!(shelf.new_symbols().is_empty());

    let other = from_elsewhere(|symbol| symbol.description = "Another resistor".into());
    let copy = shelf.take_symbol(other.clone());
    assert_eq!((copy.id, copy.name.as_str()), (other.id, "R_2"));
    assert_eq!(shelf.take_symbol(Symbol { id: SymbolId::new(), ..other }).id, copy.id, "it has been copied by now");
    let third = shelf.take_symbol(from_elsewhere(|symbol| symbol.value = "10k".into()));
    assert_eq!(third.name, "R_3");
    assert_eq!(names(shelf.new_symbols(), |symbol| &symbol.name), ["R_2", "R_3"]);
    assert_eq!(shelf.catalog().symbols[..sample.symbols.len()], sample.symbols, "nothing that was there changes");
}

#[test]
fn equal_parts_with_different_names_stay_two() {
    let sample = Sample::new();
    let mut shelf = Shelf::new(sample.catalog());
    let twin =
        Footprint { id: FootprintId::new(), name: "R_0603_big".into(), ..Footprint::clone(sample.footprint("R_0603")) };
    let copy = shelf.take_footprint(twin.clone());
    assert_eq!((copy.id, copy.name.as_str()), (twin.id, "R_0603_big"));
    assert_eq!(names(shelf.new_footprints(), |footprint| &footprint.name), ["R_0603_big"]);
    assert!(shelf.catalog().footprint(twin.id).is_ok());
}

#[test]
fn what_only_the_project_knows_about_a_footprint_does_not_make_it_another() {
    let sample = Sample::new();
    let model = |copy: Option<&str>| ComponentModel {
        file: "Pins.3dshapes/Pins_1x02.step".into(),
        copy: copy.map(str::to_owned),
        offset: Default::default(),
        rotation: Default::default(),
        scale: [Ratio::ONE; 3],
    };
    let header = sample.footprint("Pins_1x02");
    let from_library = Footprint { models: vec![model(None)], height: None, ..Footprint::clone(header) };
    let own = Footprint {
        models: vec![model(Some("0123.step"))],
        height: Some(Length::from_um(8_500)),
        ..from_library.clone()
    };
    let own = Arc::new(own);
    let mut shelf = Shelf::new(Catalog { symbols: &[], footprints: std::slice::from_ref(&own) });
    let again = Footprint { id: FootprintId::new(), ..from_library };
    assert!(Arc::ptr_eq(&shelf.take_footprint(again.clone()), &own));
    let elsewhere = Footprint { models: vec![model(Some("4567.step"))], ..again.clone() };
    assert_eq!(shelf.take_footprint(elsewhere).name, "Pins_1x02_2", "another shape under the same name");
    let lower = Footprint { height: Some(Length::from_um(2_500)), ..again };
    assert_eq!(shelf.take_footprint(lower).name, "Pins_1x02_3");
}
