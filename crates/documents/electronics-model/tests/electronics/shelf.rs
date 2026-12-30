use std::sync::Arc;

use allsmith_electronics_model::{
    testing::{Sample, simulating::model_from_file},
    *,
};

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
        copy: copy.map(str::to_owned),
        ..ComponentModel::new("Pins.3dshapes/Pins_1x02.step")
    };
    let header = sample.footprint("Pins_1x02");
    let from_library = Footprint { models: vec![model(None)], height: None, ..Footprint::clone(header) };
    let own = Footprint {
        models: vec![model(Some("0123.step"))],
        height: Some(Length::from_um(8_500)),
        ..from_library.clone()
    };
    let own = Arc::new(own);
    let mut shelf = Shelf::new(Catalog { footprints: std::slice::from_ref(&own), ..Catalog::default() });
    let again = Footprint { id: FootprintId::new(), ..from_library };
    assert!(Arc::ptr_eq(&shelf.take_footprint(again.clone()), &own));
    let elsewhere = Footprint { models: vec![model(Some("4567.step"))], ..again.clone() };
    assert_eq!(shelf.take_footprint(elsewhere).name, "Pins_1x02_2", "another shape under the same name");
    let lower = Footprint { height: Some(Length::from_um(2_500)), ..again };
    assert_eq!(shelf.take_footprint(lower).name, "Pins_1x02_3");
}

#[test]
fn t_session_95_a_footprint_that_was_given_other_shapes_is_still_the_one_of_the_library() {
    let sample = Sample::new();
    let named = || ComponentModel::new("Pins.3dshapes/Pins_1x02.step");
    let from_library = Footprint { models: vec![named()], ..Footprint::clone(sample.footprint("Pins_1x02")) };
    let origin = ShapeOrigin::File { source: String::new(), license: String::new() };
    let chosen =
        ComponentModel { copy: Some("0123.step".into()), origin: Some(origin), ..ComponentModel::new("a.step") };
    for models in [vec![named(), chosen.clone()], vec![chosen]] {
        let own = Arc::new(Footprint { models, ..from_library.clone() });
        let mut shelf = Shelf::new(Catalog { footprints: std::slice::from_ref(&own), ..Catalog::default() });
        let again = shelf.take_footprint(Footprint { id: FootprintId::new(), ..from_library.clone() });
        assert!(Arc::ptr_eq(&again, &own), "{:?}", own.models);
    }
}

#[test]
fn models_that_behave_the_same_are_one_whatever_they_are_called() {
    let lines = ["D1 A K DM", ".model DM D"];
    let own = Arc::new(model_from_file("Own", &["A", "K"], &lines));
    let mut shelf = Shelf::new(Catalog { simulation_models: std::slice::from_ref(&own), ..Catalog::default() });
    let again = |name: &str| SimulationModel { id: SimulationModelId::new(), name: name.into(), ..(*own).clone() };
    assert_eq!(shelf.take_simulation_model(again("Another name")).id, own.id);
    assert!(shelf.new_simulation_models().is_empty());

    let other = model_from_file("Own", &["A", "K"], &["D1 A K DM", ".model DM D IS=1p"]);
    assert_eq!(shelf.take_simulation_model(other.clone()).id, other.id, "the name alone does not make it the same");
    let twin = SimulationModel { id: SimulationModelId::new(), ..other.clone() };
    assert_eq!(shelf.take_simulation_model(twin).id, other.id);
    assert_eq!(names(shelf.new_simulation_models(), |model| &model.name), ["Own"]);
    assert_eq!(shelf.catalog().simulation_models.len(), 2);
}
