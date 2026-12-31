//! T-KICAD-31: 3D shapes of KiCad, of which a project keeps copies that only allsmith finds. T-KICAD-32: those that
//! came from files, which go out with the footprint.

use std::sync::Arc;

use allsmith_electronics_model::{
    Angle, ComponentModel, Footprint, ShapeOrigin,
    testing::{Sample, header},
};
use allsmith_kicad_format::{
    SavedFile, SavedProject, SavedShape, ShapeFolder, Source, read_footprint, write_footprint,
    write_footprint_with_shapes, write_project,
};

use super::{
    everything::length,
    support::{file, losses, read_again, settled},
};

/// A socket, and a plug that is moved and turned.
fn shapes(copies: Option<[&str; 2]>) -> Vec<ComponentModel> {
    let [socket, plug] = copies.map_or([None, None], |names| names.map(|name| Some(name.to_owned())));
    let socket = ComponentModel { copy: socket, ..ComponentModel::new("Connector.3dshapes/Socket.step") };
    let plug = ComponentModel {
        copy: plug,
        offset: [length(1.5), length(-0.25), length(8.5)],
        rotation: [Angle::ZERO, Angle::ZERO, Angle::from_degrees(-90)],
        ..ComponentModel::new("Connector.3dshapes/Plug.step")
    };
    vec![socket, plug]
}

fn copied_shapes() -> Vec<ComponentModel> {
    shapes(Some(["1f0e.step", "2a5b.step"]))
}

fn times_named(text: &str, shape: &str) -> usize {
    text.matches(&format!("(model \"${{KICAD10_3DMODEL_DIR}}/Connector.3dshapes/{shape}.step\"")).count()
}

#[test]
fn t_kicad_31_a_footprint_for_a_library_keeps_its_shapes() {
    for count in 1..=2 {
        let copied = Footprint { models: copied_shapes()[..count].to_vec(), ..header("Pins") };
        let written = write_footprint(&copied, "");
        assert_eq!(written.left_out, []);
        assert_eq!([times_named(&written.text, "Socket"), times_named(&written.text, "Plug")], [1, count - 1]);

        let read = read_footprint(Source { file: "part", text: &written.text }).unwrap();
        assert_eq!(read.item.part.models, shapes(None)[..count]);
        let without_copies = Footprint { models: shapes(None)[..count].to_vec(), ..copied };
        assert_eq!(written, write_footprint(&without_copies, ""));
    }
}

#[test]
fn t_kicad_31_a_board_and_the_library_beside_it_keep_them_too() {
    let mut sample = Sample::new().with("R", &["R1", "R2"]);
    sample.footprints.iter_mut().for_each(|footprint| Arc::make_mut(footprint).models = copied_shapes());
    let state = settled(&sample, sample.board());
    let saved = write_project("Sample", None, Some(&state), &[]).unwrap();
    assert_eq!(losses(&saved), []);

    let board = file(&saved, "Sample.kicad_pcb").unwrap();
    assert_eq!([times_named(board, "Socket"), times_named(board, "Plug")], [2, 2]);
    let library = saved.files.iter().find(|file| file.path.ends_with(".kicad_mod")).unwrap();
    assert_eq!(times_named(file(&saved, &library.path).unwrap(), "Plug"), 1);

    let again = read_again(&saved).item.footprints;
    assert!(!again.is_empty());
    again.iter().for_each(|footprint| assert_eq!(footprint.models, shapes(None)));
}

fn from_file(copy: &str, file: &str) -> ComponentModel {
    let origin = ShapeOrigin::File { source: "https://example.org/${1}".into(), license: "CC0 {slash}".into() };
    ComponentModel { copy: Some(copy.into()), origin: Some(origin), ..ComponentModel::new(file) }
}

/// What the shapes are called that a file names.
fn names_of_shapes(text: &str) -> Vec<&str> {
    let after = text.split("(model \"").skip(1);
    after.map(|rest| rest.split('"').next().unwrap().rsplit_once('/').unwrap().1).collect()
}

/// A board with these shapes on the footprint of R1 and R2.
fn saved(shapes: &[ComponentModel]) -> SavedProject {
    let mut sample = Sample::new().with("R", &["R1", "R2"]);
    let used = sample.circuit.components[0].footprint.unwrap();
    let footprint = sample.footprints.iter_mut().find(|footprint| footprint.id == used).unwrap();
    Arc::make_mut(footprint).models = shapes.to_vec();
    write_project("My board", None, Some(&settled(&sample, sample.board())), &[]).unwrap()
}

#[test]
fn t_kicad_32_a_shape_from_a_file_goes_out_beside_the_board() {
    let [_, plug] = copied_shapes().try_into().unwrap();
    let own = from_file("3c6d.step", "Socket.STEP").placed(&plug.place());
    let saved = saved(&[own, plug]);
    assert_eq!(losses(&saved), []);
    let path = "My_board.3dshapes/Socket.STEP".to_owned();
    assert_eq!(saved.shapes, [SavedShape { path, copy: "3c6d.step".into() }], "once for the board and its library");

    let named = "(model \"${KIPRJMOD}/My_board.3dshapes/Socket.STEP\"";
    let library = saved.files.iter().find(|file| file.path.ends_with(".kicad_mod")).unwrap();
    for (text, times) in [(file(&saved, "My_board.kicad_pcb"), 2), (file(&saved, &library.path), 1)] {
        let text = text.unwrap();
        assert_eq!([text.matches(named).count(), times_named(text, "Plug")], [times; 2]);
        assert_eq!(text.matches("(property \"Source of Socket.STEP\"").count(), times);
    }
    let missing = read_again(&saved).left_out;
    assert_eq!(missing.iter().filter(|lost| lost.what == "additional fields").count(), 0, "{missing:?}");
}

#[test]
fn t_kicad_32_every_file_has_a_name_of_its_own() {
    let file = |copy: &str, name: &str| from_file(copy, name);
    let kicads = ComponentModel {
        origin: Some(ShapeOrigin::Similar { instead_of: "Socket.3dshapes/None.step".into() }),
        ..copied_shapes().remove(0)
    };
    for (shapes, names) in [
        (vec![file("a", "SW.step"), file("b", "sw.step")], vec!["SW.step", "sw_2.step"]),
        (vec![file("b", "SW.step"), file("a", "SW.step")], vec!["SW_2.step", "SW.step"]),
        (vec![file("a", "SW.step"), file("a", "Other.step")], vec!["Other.step"; 2]),
        (vec![file("a", "C:\\parts\\what: a \"switch\"?.stp")], vec!["what_ a _switch__.stp"]),
        (vec![file("a", "con.step")], vec!["_con.step"]),
        (vec![file("a", "50% of ${X}.step")], vec!["50_ of _{X}.step"]),
        (vec![file("a", "switch.txt")], vec!["switch.txt.step"]),
        (vec![file("a", ".step")], vec!["unnamed.step"]),
        (vec![kicads], vec!["Socket.step"]),
    ] {
        let from_files = shapes.iter().filter(|shape| shape.is_from_file()).count();
        let saved = saved(&shapes);
        let board = saved.files.iter().find(|file| file.path.ends_with(".kicad_pcb")).unwrap();
        assert_eq!(names_of_shapes(text_of(board)), names.repeat(2), "R1 and R2");
        let mut written: Vec<_> = saved.shapes.iter().map(|shape| shape.path.rsplit_once('/').unwrap().1).collect();
        let mut expected = if from_files == 0 { Vec::new() } else { names };
        written.sort_unstable();
        expected.sort_unstable();
        expected.dedup();
        assert_eq!(written, expected);
    }
}

fn text_of(file: &SavedFile) -> &str {
    std::str::from_utf8(&file.bytes).unwrap()
}

#[test]
fn t_kicad_32_an_own_library_names_the_whole_path_and_gives_the_shape_back() {
    let folder = ShapeFolder {
        path: "C:/My parts/Own.3dshapes".into(),
        files: [("3c6d.step".to_owned(), "SW_2.step".to_owned())].into(),
    };
    let [socket, plug] = copied_shapes().try_into().unwrap();
    let own = from_file("3c6d.step", "SW.step").placed(&plug.place());
    let part = Footprint { models: vec![socket.clone(), own.clone(), plug], ..header("Pins") };
    let written = write_footprint_with_shapes(&part, "", &folder);
    assert_eq!(written.left_out, []);

    let read = read_footprint(Source { file: "part", text: &written.text }).unwrap();
    let [found] = &read.item.other_shapes[..] else { panic!("{:?}", read.item.other_shapes) };
    let expected = ComponentModel { file: "SW_2.step".into(), copy: None, ..own };
    assert_eq!((&*found.path, &found.shape, found.after), ("C:/My parts/Own.3dshapes/SW_2.step", &expected, 1));
    assert_eq!(read.item.part.models, shapes(None), "those of KiCad");
    let listed: Vec<_> = read.left_out.iter().map(|lost| lost.what.as_str()).collect();
    assert_eq!(listed, ["3D shapes from elsewhere"], "the caller can still find it");
}

/// Even if it is called like one of KiCad's.
#[test]
fn t_kicad_32_a_shape_whose_file_nobody_has_is_listed_as_left_out() {
    let own = ComponentModel { copy: None, ..from_file("", "Connector.3dshapes/Socket.step") };
    let kicads = Footprint { models: copied_shapes()[1..].to_vec(), ..header("Pins") };
    let with_own = Footprint { models: vec![own, kicads.models[0].clone()], ..kicads.clone() };
    let written = write_footprint(&with_own, "");
    assert_eq!(written.text, write_footprint(&kicads, "").text);
    let listed: Vec<_> = written.left_out.iter().map(|entry| (entry.what.as_str(), entry.count)).collect();
    assert_eq!(listed, [("3D shapes from elsewhere", 1)]);

    let saved = saved(&with_own.models);
    let board = file(&saved, "My_board.kicad_pcb").unwrap();
    assert_eq!([times_named(board, "Socket"), times_named(board, "Plug")], [0, 2]);
    let listed: Vec<_> = losses(&saved).into_iter().map(|(what, _)| what).collect();
    assert_eq!(listed, ["3D shapes from elsewhere"]);
    assert_eq!(saved.shapes, []);
}

/// Nobody but us writes these fields, so everything else that looks like them is still a field.
#[test]
fn t_kicad_32_only_fields_about_shapes_are_taken_for_them() {
    let fields = |name: &str| {
        let written = write_footprint(&header("Pins"), "").text;
        let end = "(embedded_fonts";
        assert!(written.contains(end));
        let field = format!("(property \"{name}\" \"x\" (at 0 0 0) (layer \"F.Fab\") (hide yes)) {end}");
        read_footprint(Source { file: "part", text: &written.replacen(end, &field, 1) }).unwrap().left_out.len()
    };
    let known = ["Source of SW.step", "License of a b.STP"].map(fields);
    let others = ["Source of truth", "Source", "source of SW.step", "Origin of SW.step"].map(fields);
    assert_eq!((known, others), ([0; 2], [1; 4]));
}
