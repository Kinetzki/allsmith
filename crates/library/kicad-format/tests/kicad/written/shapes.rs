//! T-KICAD-31: 3D shapes of KiCad, of which a project keeps copies that only allsmith finds.

use std::sync::Arc;

use allsmith_electronics_model::{
    Angle, ComponentModel, Footprint, Length, Ratio,
    testing::{Sample, header},
};
use allsmith_kicad_format::{Source, read_footprint, write_footprint, write_project};

use super::{
    everything::length,
    support::{file, losses, read_again, settled},
};

/// A socket, and a plug that is moved and turned.
fn shapes(copies: Option<[&str; 2]>) -> Vec<ComponentModel> {
    let [socket, plug] = copies.map_or([None, None], |names| names.map(|name| Some(name.to_owned())));
    let socket = ComponentModel {
        file: "Connector.3dshapes/Socket.step".into(),
        copy: socket,
        offset: [Length::ZERO; 3],
        rotation: [Angle::ZERO; 3],
        scale: [Ratio::ONE; 3],
    };
    let plug = ComponentModel {
        file: "Connector.3dshapes/Plug.step".into(),
        copy: plug,
        offset: [length(1.5), length(-0.25), length(8.5)],
        rotation: [Angle::ZERO, Angle::ZERO, Angle::from_degrees(-90)],
        ..socket.clone()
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
