//! A board with components of any size, and what becomes of it.

use std::sync::Arc;

use allsmith_board_checker::check;
use allsmith_board_tools::{BoardTool, Outcome, ToolError, work_out};
use allsmith_copper_filler::{Ground, fill};
use allsmith_copper_geometry::{
    Copper,
    testing::{Scene, footprint, mm, pad, placed, rectangle, round, surface_pad},
};
use allsmith_electronics_model::{
    Angle, BoardEdit, Bounds, Catalog, ComponentId, Layer, LayerDrawing, Length, LooseFootprint, LooseId, Pad, PadKind,
    Placement, Point, Shape, Side, TextPlace, Track, Via, apply::edited_board,
};
use allsmith_electronics_state::{BoardItem, BoardProblem, BoardRule, BoardState, FootprintOwner, PlacedFootprint};

pub struct Bench {
    pub scene: Scene,
}

impl Bench {
    /// 100 x 100 mm with two layers.
    pub fn new() -> Self {
        let mut scene = Scene::new(2);
        scene.edge(&rectangle([0.0, 0.0], [100.0, 100.0]), &[]);
        Self { scene }
    }

    /// Its courtyard has this width and height, with the origin in its middle.
    pub fn component(&mut self, reference: &str, [width, height]: [f64; 2], at: [f64; 2]) -> &mut PlacedFootprint {
        self.with_courtyard(reference, [-width / 2.0, -height / 2.0], [width / 2.0, height / 2.0], at)
    }

    /// From one corner to the opposite one, as seen from the origin of the footprint.
    pub fn with_courtyard(
        &mut self,
        reference: &str,
        from: [f64; 2],
        to: [f64; 2],
        at: [f64; 2],
    ) -> &mut PlacedFootprint {
        let mut own = footprint(vec![surface_pad(round(0.2))]);
        own.drawings.push(LayerDrawing {
            layer: Layer::Courtyard(Side::Front),
            shape: Shape::Rectangle { from: mm(from[0], from[1]), to: mm(to[0], to[1]) },
            width: Length::from_um(50),
            filled: false,
        });
        self.scene.footprint(PlacedFootprint {
            reference: reference.into(),
            ..placed(own, mm(at[0], at[1]), 0, Side::Front)
        });
        Arc::make_mut(self.scene.footprints.last_mut().expect("one was just set down"))
    }

    /// The same without a component of the circuit.
    pub fn loose(&mut self, reference: &str, size: [f64; 2], at: [f64; 2]) -> LooseId {
        let id = LooseId::new();
        let placed = self.component(reference, size, at);
        placed.owner = FootprintOwner::Loose(id);
        let loose = LooseFootprint {
            id,
            reference: reference.into(),
            value: String::new(),
            footprint: placed.footprint.id,
            at: placed.at,
            angle: placed.angle,
            side: placed.side,
            locked: false,
            fitted: true,
            presence: placed.presence,
            pads: Default::default(),
            reference_text: None,
            value_text: None,
        };
        self.scene.board.loose.push(Arc::new(loose));
        id
    }

    /// Two more layers. On the first of them lies an area of VCC with this outline and a pin at each of these places.
    pub fn power_plane(&mut self, outline: &[[f64; 2]], pins: [[f64; 2]; 2]) {
        self.scene.board.copper_layers = 4;
        self.scene.area_of("VCC", &["In1.Cu"], outline);
        for at in pins {
            self.scene.pad_of("VCC", pin(1.6), at, Side::Front);
        }
        for placed in &mut self.scene.footprints {
            Arc::make_mut(placed).copper_layers = 4;
        }
    }

    pub fn state(&self) -> BoardState {
        BoardState {
            board: Arc::new(self.scene.board.clone()),
            outline: self.scene.outline.clone(),
            footprints: self.scene.footprints.clone(),
            open_connections: Vec::new(),
            areas: Vec::new(),
            bare_vias: Default::default(),
            problems: Vec::new(),
            is_settled: true,
        }
    }

    /// With its areas filled.
    pub fn settled(&self) -> Settled {
        Settled::new(self.state())
    }

    pub fn work_out(&self, tool: &BoardTool) -> Result<Outcome, ToolError> {
        work_out(&self.state(), &self.scene.copper(), tool, &|| true)
    }

    /// The board once the tool was used, and what came of it.
    pub fn used(&self, tool: &BoardTool) -> (BoardState, Outcome) {
        let mut state = self.state();
        let outcome = self.work_out(tool).expect("the tool can be used");
        for edit in &outcome.edits {
            move_footprints(&mut state.footprints, edit);
        }
        (state, outcome)
    }
}

/// A board as the session hands it to the tools, with its areas filled and its problems found.
pub struct Settled {
    pub state: BoardState,
    pub copper: Copper,
}

impl Settled {
    fn new(state: BoardState) -> Self {
        let BoardState { board, outline, footprints, .. } = &state;
        let copper = Copper::new(board, footprints);
        let ground = Ground { board, outline, footprints, copper: &copper };
        let areas = fill(&ground, &[], &|| true).expect("the result is wanted");
        let copper = copper.with_areas(&areas);
        let open_connections = copper.open_connections();
        let mut state = BoardState { areas, open_connections, bare_vias: copper.bare_vias().clone(), ..state };
        state.problems = check(&state, &copper);
        Self { state, copper }
    }

    pub fn work_out(&self, tool: &BoardTool) -> Result<Outcome, ToolError> {
        work_out(&self.state, &self.copper, tool, &|| true)
    }

    pub fn used(&self, tool: &BoardTool) -> (Self, Outcome) {
        let outcome = self.work_out(tool).expect("the tool can be used");
        (self.after(&outcome.edits), outcome)
    }

    pub fn after(&self, edits: &[BoardEdit]) -> Self {
        let mut footprints = self.state.footprints.clone();
        let (places, others): (Vec<_>, Vec<_>) =
            edits.iter().cloned().partition(|edit| matches!(edit, BoardEdit::Place { .. }));
        for edit in &places {
            move_footprints(&mut footprints, edit);
        }
        let nothing = Catalog { symbols: &[], footprints: &[], simulation_models: &[] };
        let board = edited_board(&self.state.board, None, nothing, &others).expect("the edits fit the board");
        Self::new(BoardState { board: Arc::new(board), footprints, ..self.state.clone() })
    }

    pub fn problems(&self) -> &[BoardProblem] {
        &self.state.problems
    }

    pub fn broken_rules(&self) -> Vec<BoardRule> {
        self.problems().iter().map(|problem| problem.rule).collect()
    }

    pub fn tracks(&self) -> &[Arc<Track>] {
        &self.state.board.tracks
    }

    pub fn vias(&self) -> &[Arc<Via>] {
        &self.state.board.vias
    }

    /// In millimetres, by height from the top and then from the left.
    pub fn via_places(&self) -> Vec<[f64; 2]> {
        let mut places: Vec<_> = self.vias().iter().map(|via| via.at).collect();
        places.sort_unstable_by_key(|at| (-at.y, at.x));
        places.into_iter().map(<[f64; 2]>::from).collect()
    }
}

/// The outline of two squares and a narrow way between them, from the bottom left to the top right of each.
pub fn dumbbell(left: [[f64; 2]; 2], way: [f64; 2], right: [[f64; 2]; 2]) -> Vec<[f64; 2]> {
    let ([[x1, y1], [x2, y2]], [low, high], [[x3, y3], [x4, y4]]) = (left, way, right);
    let below = [[x1, y1], [x2, y1], [x2, low], [x3, low], [x3, y3], [x4, y3]];
    let above = [[x4, y4], [x3, y4], [x3, high], [x2, high], [x2, y2], [x1, y2]];
    [below, above].concat()
}

/// A round pad on all layers with a hole of 1 mm.
pub fn pin(diameter: f64) -> Pad {
    pad(PadKind::Through, Point::ORIGIN, round(diameter), &["*.Cu", "*.Mask"])
}

/// Their references and values move as well.
fn move_footprints(footprints: &mut [Arc<PlacedFootprint>], edit: &BoardEdit) {
    let mut place = |owner, at: Point, angle: Angle, side: Side, texts: [Option<TextPlace>; 2]| {
        let mut standing = footprints.iter_mut().filter(|placed| placed.owner == owner);
        let placed = Arc::make_mut(standing.next().expect("only what is on the board is moved"));
        (placed.at, placed.angle, placed.side, placed.is_placed) = (at, angle, side, true);
        [placed.reference_place, placed.value_place] = texts;
    };
    match edit {
        BoardEdit::Place { placement } => {
            let Placement { component, at, angle, side, reference_text, value_text, .. } = *placement;
            place(FootprintOwner::Component(component), at, angle, side, [reference_text, value_text]);
        }
        BoardEdit::Draw { loose, .. } => {
            for &LooseFootprint { id, at, angle, side, reference_text, value_text, .. } in loose {
                place(FootprintOwner::Loose(id), at, angle, side, [reference_text, value_text]);
            }
        }
        edit => panic!("components are only placed, but there is {edit:?}"),
    }
}

pub fn names(references: &[&str]) -> Vec<String> {
    references.iter().map(|reference| (*reference).to_owned()).collect()
}

pub fn found<'a>(state: &'a BoardState, reference: &str) -> &'a PlacedFootprint {
    state.footprints.iter().find(|placed| placed.reference == reference).expect("the component is on the board")
}

pub fn component_of(state: &BoardState, reference: &str) -> ComponentId {
    match found(state, reference).owner {
        FootprintOwner::Component(id) => id,
        FootprintOwner::Loose(_) => panic!("{reference} is no component"),
    }
}

/// Around its courtyard as it lies on the board.
pub fn room(state: &BoardState, reference: &str) -> Bounds {
    let placed = found(state, reference);
    let corners = placed.footprint.drawings[0].shape.path();
    Bounds::of(corners.into_iter().map(|corner| placed.frame().point(corner))).expect("it has a courtyard")
}

pub fn item(state: &BoardState, reference: &str) -> BoardItem {
    BoardItem::Footprint(found(state, reference).owner)
}

/// Of the remarks as whole sentences.
pub fn sentences(remarks: &[allsmith_board_tools::Remark]) -> Vec<String> {
    remarks.iter().map(|remark| format!("{} {}", remark.what, remark.reason)).collect()
}
