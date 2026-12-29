use std::sync::Arc;

use allsmith_doc_checks::{Check, DocError, Identified, Within, invalid, not_found, unique_ids};

use super::{
    accepted::{accept, take_back},
    copper::{rename_nets, split_net},
    items::Index,
};
use crate::{
    Area, Board, BoardDrawing, BoardEdit, BoardText, Catalog, Circuit, Component, ComponentId, CopperThickness, Length,
    LooseFootprint, LooseId, Placement, Track, Via, check, limits::MAX_COMPONENTS,
};

pub fn edited_board(
    board: &Board,
    circuit: Option<&Circuit>,
    catalog: Catalog,
    edits: &[BoardEdit],
) -> Result<Board, DocError> {
    let mut editor = BoardEditor::new(board.clone(), circuit);
    for (index, edit) in edits.iter().enumerate() {
        editor.carry_out(catalog, edit).within_item("edits", index)?;
    }
    Ok(editor.into_board())
}

/// Carries out one edit after the other. After an error, what it holds is of no use.
pub struct BoardEditor<'a> {
    board: Board,
    circuit: Option<&'a Circuit>,
    places: Places,
}

#[derive(Default)]
struct Places {
    tracks: Index<Track>,
    vias: Index<Via>,
    areas: Index<Area>,
    texts: Index<BoardText>,
    drawings: Index<BoardDrawing>,
    loose: Index<LooseFootprint>,
}

impl<'a> BoardEditor<'a> {
    /// `circuit` is the one of the board, if it has one.
    pub fn new(board: Board, circuit: Option<&'a Circuit>) -> Self {
        Self { board, circuit, places: Places::default() }
    }

    pub fn board(&self) -> &Board {
        &self.board
    }

    pub fn into_board(self) -> Board {
        self.board
    }

    pub fn carry_out(&mut self, catalog: Catalog, edit: &BoardEdit) -> Check {
        let Self { board, places, .. } = self;
        match edit {
            BoardEdit::SetOutline { outline } => {
                check::outline(outline).within("outline")?;
                board.outline = outline.clone();
                Ok(())
            }
            BoardEdit::SetLayers { copper_layers, thickness, copper_thickness } => {
                set_layers(board, *copper_layers, *thickness, *copper_thickness)
            }
            BoardEdit::SetRules { rules } => {
                check::rules(rules).within("rules")?;
                board.rules = rules.clone();
                Ok(())
            }
            BoardEdit::SetOpenings { openings } => {
                check::openings(openings).within("openings")?;
                board.openings = *openings;
                Ok(())
            }
            BoardEdit::Place { placement } => self.place(catalog, placement).within("placement"),
            BoardEdit::TakeOff { components } => components.iter().try_for_each(|id| self.take_off(*id)),
            BoardEdit::Lay { tracks, vias } => {
                let copper_layers = board.copper_layers;
                checked("tracks", tracks, |track| check::track(track, copper_layers))?;
                checked("vias", vias, |via| check::via(via, copper_layers))?;
                places.tracks.put(&mut board.tracks, tracks);
                places.vias.put(&mut board.vias, vias);
                check::counts_of_board(board)
            }
            BoardEdit::Draw { areas, texts, drawings, loose } => {
                checked("areas", areas, check::area)?;
                checked("texts", texts, check::board_text)?;
                checked("drawings", drawings, check::board_drawing)?;
                checked("loose", loose, |loose| self.loose_footprint(catalog, loose))?;
                let Self { board, places, .. } = self;
                places.areas.put(&mut board.areas, areas);
                places.texts.put(&mut board.texts, texts);
                places.drawings.put(&mut board.drawings, drawings);
                places.loose.put(&mut board.loose, loose);
                check::counts_of_board(board)
            }
            BoardEdit::Delete { tracks, vias, areas, texts, drawings, loose } => {
                loose.iter().filter_map(|id| loose_on(board, *id)).try_for_each(is_free)?;
                places.tracks.take(&mut board.tracks, tracks)?;
                places.vias.take(&mut board.vias, vias)?;
                places.areas.take(&mut board.areas, areas)?;
                places.texts.take(&mut board.texts, texts)?;
                places.drawings.take(&mut board.drawings, drawings)?;
                places.loose.take(&mut board.loose, loose)
            }
            BoardEdit::RenameNets { names } => rename_nets(board, names),
            BoardEdit::SplitNet { net, into, is_new, copper } => split_net(board, net, into, *is_new, copper),
            BoardEdit::AcceptProblem { problem } => accept(&mut board.accepted, problem),
            BoardEdit::TakeBackAccepted { rule, items } => take_back(&mut board.accepted, rule, items),
        }
    }

    fn component(&self, id: ComponentId) -> Result<&Component, DocError> {
        let component = self.circuit.and_then(|circuit| circuit.component(id));
        component.map(AsRef::as_ref).ok_or_else(|| not_found::<Component>(id))
    }

    fn place(&mut self, catalog: Catalog, placement: &Placement) -> Check {
        let component = self.component(placement.component)?;
        let Some(footprint) = component.footprint else {
            return Err(invalid("component", format!("{} has no footprint", component.reference)));
        };
        catalog.footprint(footprint)?;
        check::placement(placement)?;
        let before = self.board.placements.iter().position(|existing| existing.component == placement.component);
        match before {
            Some(place) => {
                let before = &self.board.placements[place];
                let has_moved =
                    (before.at, before.angle, before.side) != (placement.at, placement.angle, placement.side);
                if before.locked && has_moved {
                    return Err(DocError::Locked { reference: component.reference.clone() });
                }
                self.board.placements[place] = Arc::new(placement.clone());
            }
            None => self.board.placements.push(Arc::new(placement.clone())),
        }
        check::at_most("components", self.board.placements.len() + self.board.loose.len(), MAX_COMPONENTS)
    }

    /// A component without a place stays as it is.
    fn take_off(&mut self, id: ComponentId) -> Check {
        let component = self.component(id)?;
        if self.board.placement(id).is_some_and(|placement| placement.locked) {
            return Err(DocError::Locked { reference: component.reference.clone() });
        }
        self.board.placements.retain(|placement| placement.component != id);
        Ok(())
    }

    fn loose_footprint(&self, catalog: Catalog, loose: &LooseFootprint) -> Check {
        check::loose_footprint(loose)?;
        let before = loose_on(&self.board, loose.id);
        if let Some(before) = before
            && (before.at, before.angle, before.side) != (loose.at, loose.angle, loose.side)
        {
            is_free(before)?;
        }
        // One that the project has lost may stay, but not come in (A168).
        if before.is_some_and(|before| before.footprint == loose.footprint && before.pads == loose.pads) {
            return Ok(());
        }
        let footprint = catalog.footprint(loose.footprint)?;
        let is_missing = |number: &&String| !footprint.pads.iter().any(|pad| pad.number == **number);
        match loose.pads.keys().find(is_missing) {
            Some(number) => Err(DocError::NotFound { what: "pad", id: number.clone() }),
            None => Ok(()),
        }
    }
}

fn loose_on(board: &Board, id: LooseId) -> Option<&LooseFootprint> {
    board.loose.iter().find(|loose| loose.id == id).map(AsRef::as_ref)
}

fn is_free(loose: &LooseFootprint) -> Check {
    if !loose.locked {
        return Ok(());
    }
    let reference = Some(&loose.reference).filter(|reference| !reference.is_empty());
    Err(DocError::Locked { reference: reference.map_or_else(|| "the footprint".to_owned(), String::clone) })
}

/// Checks the items of an edit, which must not name one twice.
fn checked<T: Identified>(list: &str, items: &[T], check: impl Fn(&T) -> Check) -> Check {
    unique_ids(list, items)?;
    items.iter().enumerate().try_for_each(|(index, item)| check(item).within_item(list, index))
}

fn set_layers(board: &mut Board, copper_layers: u8, thickness: Length, copper_thickness: CopperThickness) -> Check {
    check::layers(copper_layers, thickness)?;
    check::copper_thickness(copper_thickness).within("copper_thickness")?;
    let copper = copper_thickness.total(copper_layers);
    if thickness <= copper {
        let reason = format!("the board has to be thicker than the {} mm of all its copper together", copper.mm());
        return Err(invalid("thickness", reason));
    }
    let tracks = board.tracks.iter().filter(|track| check::track(track, copper_layers).is_err()).count();
    let vias = board.vias.iter().filter(|via| check::via(via, copper_layers).is_err()).count();
    if tracks + vias > 0 {
        let reason = format!("{tracks} track pieces and {vias} vias need a layer that would vanish");
        return Err(invalid("copper_layers", reason));
    }
    board.copper_layers = copper_layers;
    board.thickness = thickness;
    board.copper_thickness = copper_thickness;
    Ok(())
}
