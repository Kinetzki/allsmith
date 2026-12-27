//! Small boards as text.

use std::{convert::Infallible, sync::Arc};

use allsmith_electronics_model::{Board, Footprint, Length, LooseFootprint, NetName, Point};
use allsmith_electronics_state::BoardState;
use allsmith_kicad_format::{
    KicadError, KicadProject, LeftOut, ProjectError, Reading, read_project, testing::no_models,
};

use super::ours;

pub const FILE: &str = "board.kicad_pcb";

/// Of KiCad 10, with two copper layers and with the origin at 100, 100 on KiCad's sheet.
const HEAD: &str = "(kicad_pcb (version 20260206) (general (thickness 1.6)) \
    (layers (0 \"F.Cu\" signal) (2 \"B.Cu\" signal)) (setup (aux_axis_origin 100 100))";

pub struct Read {
    pub board: Board,
    pub footprints: Vec<Footprint>,
    pub left_out: Vec<LeftOut>,
}

impl Read {
    /// What was left out, how often, and the line of the first one.
    pub fn summary(&self) -> Vec<(&str, u32, u32)> {
        assert!(self.left_out.iter().all(|entry| entry.file == FILE));
        self.left_out.iter().map(|entry| (entry.what.as_str(), entry.count, entry.line)).collect()
    }

    pub fn loose(&self, reference: &str) -> &LooseFootprint {
        self.board.loose.iter().find(|loose| loose.reference == reference).expect("a footprint has this reference")
    }

    pub fn state(self) -> Arc<BoardState> {
        ours::state(KicadProject {
            circuit: None,
            board: Some(self.board),
            symbols: Vec::new(),
            models: Vec::new(),
            footprints: self.footprints,
            pads: Default::default(),
            wanted: Default::default(),
            differences: Vec::new(),
        })
    }
}

/// Its contents begin on the second line.
pub fn board_file(contents: &str) -> String {
    format!("{HEAD}\n{contents})")
}

pub fn read(contents: &str) -> Read {
    read_file(&board_file(contents)).unwrap()
}

pub fn read_file(board: &str) -> Result<Read, KicadError> {
    read_with_settings(board, None)
}

/// `settings` is the contents of the `.kicad_pro` beside the board.
pub fn read_with_settings(board: &str, settings: Option<&str>) -> Result<Read, KicadError> {
    let file = |path: &str| {
        let contents = match path {
            FILE => Some(board),
            "board.kicad_pro" => settings,
            _ => None,
        };
        Ok::<_, Infallible>(contents.map(|contents| contents.as_bytes().to_vec()))
    };
    match read_project("board", &file, &no_models) {
        Ok(Reading { item, left_out }) => {
            ours::assert_fits_the_model(&item);
            Ok(Read { board: item.board.unwrap(), footprints: item.footprints, left_out })
        }
        Err(ProjectError::Kicad(error)) => Err(error),
        Err(error) => panic!("{error}"),
    }
}

/// A place on our board.
pub fn mm(x: f64, y: f64) -> Point {
    Point::try_from([x, y]).unwrap()
}

pub fn length(mm: f64) -> Length {
    Length::try_from(mm).unwrap()
}

pub fn net(name: &str) -> Option<NetName> {
    Some(NetName::new(name))
}

/// The same small board as KiCad 8, 9 and 10 write it: two parts on the front and one on the back.
pub const LAMPS: [&str; 3] = [
    include_str!("files/lamp-of-kicad-8.kicad_pcb"),
    include_str!("files/lamp-of-kicad-9.kicad_pcb"),
    include_str!("files/lamp-of-kicad-10.kicad_pcb"),
];
