//! A board whose copper belongs to one net, and the circuit that splits this net.
#![allow(dead_code)]

use std::{collections::BTreeMap, sync::Arc};

use allsmith_board_sync::follow_with_copper;
use allsmith_copper_geometry::testing::{NET, Scene, footprint, mm, placed, points, rectangle, round, surface_pad};
use allsmith_electronics_model::{
    Board, BoardEdit, Catalog, ComponentId, CopperLayer, FootprintId, LooseFootprint, LooseId, NetName, Pad, Presence,
    Region, Side, apply,
};
use allsmith_electronics_state::{
    BoardItem, BoardState, FilledArea, FootprintOwner, Net, NetPin, Netlist, PlacedFootprint,
};

/// Components called by letters, with one round pad each, whose copper all belongs to `NET`.
pub struct Bench {
    pub scene: Scene,
    components: BTreeMap<char, ComponentId>,
    areas: Vec<Arc<FilledArea>>,
}

impl Bench {
    pub fn new(pads: &[(char, [f64; 2])]) -> Self {
        let mut scene = Scene::new(2);
        let components = pads.iter().map(|(letter, at)| {
            let BoardItem::Pad { owner: FootprintOwner::Component(id), .. } = scene.pad(small_pad(), *at, Side::Front)
            else {
                panic!("a component has a pad");
            };
            (*letter, id)
        });
        Self { components: components.collect(), scene, areas: Vec::new() }
    }

    /// On the front, from one letter's pad to the next.
    pub fn track(&mut self, from: [f64; 2], to: [f64; 2]) -> BoardItem {
        self.scene.track("F.Cu", from, to)
    }

    /// An area of `NET` on these layers, which is filled with an upright rectangle for each pair of corners.
    pub fn area(&mut self, layers: &[&str], pieces: &[[[f64; 2]; 2]]) -> BoardItem {
        let area = self.scene.area(layers, &rectangle([-50.0, -50.0], [50.0, 50.0])).id;
        for layer in layers {
            let pieces =
                pieces.iter().map(|[from, to]| Region { outline: points(&rectangle(*from, *to)), holes: vec![] });
            let (layer, net): (CopperLayer, _) = (layer.parse().unwrap(), Some(NET.into()));
            let filled = FilledArea { area, layer, net, pieces: pieces.collect(), islands: Vec::new(), mark: 0 };
            self.areas.push(Arc::new(filled));
        }
        BoardItem::Area(area)
    }

    /// One that no component stands for. All its pads belong to `NET`.
    pub fn loose(&mut self, pads: Vec<Pad>, at: [f64; 2]) -> LooseId {
        let id = LooseId::new();
        let placed = placed(footprint(pads), mm(at[0], at[1]), 0, Side::Front);
        let numbers = placed.footprint.pads.iter().map(|pad| (pad.number.clone(), NET.into()));
        self.scene.board.loose.push(Arc::new(LooseFootprint {
            id,
            reference: "H1".into(),
            value: String::new(),
            footprint: FootprintId::new(),
            at: placed.at,
            angle: placed.angle,
            side: placed.side,
            locked: false,
            fitted: true,
            presence: Presence::default(),
            pads: numbers.collect(),
            reference_text: None,
            value_text: None,
        }));
        self.scene.footprint(PlacedFootprint { owner: FootprintOwner::Loose(id), ..placed });
        id
    }

    /// Each net with the letters of its components.
    pub fn netlist(&self, nets: &[(&str, &str)]) -> Netlist {
        let nets = nets.iter().map(|(name, letters)| Net {
            name: NetName::new(name),
            is_named: true,
            pins: letters.chars().map(|letter| self.pin(letter)).collect(),
            wires: Vec::new(),
        });
        Netlist::new(nets.collect(), Vec::new(), BTreeMap::new())
    }

    fn pin(&self, letter: char) -> NetPin {
        NetPin { component: self.components[&letter], number: "1".into() }
    }

    pub fn state(&self) -> Arc<BoardState> {
        Arc::new(BoardState {
            board: Arc::new(self.scene.board.clone()),
            outline: self.scene.outline.clone(),
            footprints: self.scene.footprints.clone(),
            open_connections: Vec::new(),
            areas: self.areas.clone(),
            bare_vias: Default::default(),
            problems: Vec::new(),
            is_settled: true,
        })
    }

    pub fn edits(&self, before: &[(&str, &str)], after: &[(&str, &str)]) -> Vec<BoardEdit> {
        follow_with_copper(&self.scene.board, &self.netlist(before), &self.netlist(after), || self.state())
    }

    /// The nets of these items afterwards.
    pub fn nets(&self, before: &[(&str, &str)], after: &[(&str, &str)], items: &[BoardItem]) -> Vec<String> {
        let board = edited(&self.scene.board, &self.edits(before, after));
        items.iter().map(|item| net_of(&board, *item)).collect()
    }
}

pub fn small_pad() -> Pad {
    surface_pad(round(1.0))
}

pub fn edited(board: &Board, edits: &[BoardEdit]) -> Board {
    apply::edited_board(board, None, Catalog { symbols: &[], footprints: &[] }, edits).unwrap()
}

pub fn net_of(board: &Board, item: BoardItem) -> String {
    let net = match item {
        BoardItem::Track(id) => board.tracks.iter().find(|track| track.id == id).unwrap().net.as_ref(),
        BoardItem::Via(id) => board.vias.iter().find(|via| via.id == id).unwrap().net.as_ref(),
        BoardItem::Area(id) => board.areas.iter().find(|area| area.id == id).unwrap().kind.net(),
        BoardItem::Drawing(id) => board.drawings.iter().find(|drawing| drawing.id == id).unwrap().net.as_ref(),
        _ => panic!("{item} has no net of its own"),
    };
    net.unwrap().to_string()
}
