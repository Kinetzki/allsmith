use allsmith_doc_model::{BoardId, CircuitId, DrawingId, PageId};
use allsmith_electronics_model::{CopperLayer, Layer, LayerSet, Point, Side, Turn};
use allsmith_flat_scene::{FlatScene, View};
use allsmith_session::{BoardView, PartPicture, ProjectPart, ProjectView, SceneRequest};
use base64::{Engine, engine::general_purpose::STANDARD};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::size;
use crate::{
    AgentTools, ToolOutput,
    catalog::library::{self, Origin},
    errors,
    tool::{Outcome, Tool},
};

const RENDER_SHEET: &str = "\
Returns a PNG picture of a schematic page, a board or a 2D drawing as it is now, or of a symbol or footprint. Use it to \
check that nothing covers something else.

A board is seen from the front, also what lies on its back. All copper, the printed texts and the edge are shown, with \
the front copper on top. `layers` chooses others by KiCad's names, where *.Cu stands for all copper layers and *.Mask \
for both sides, and `top` the one above all others. Thin lines are connections that still need a track.

A drawing looks like its PDF. Symbols and footprints are named as search_library shows them, and `from: \"project\"` \
shows the copy that the project uses, with its corrections.

`area` shows only a part, with its lower left and upper right corner in millimetres.

Examples: render_sheet {sheet: {type: \"circuit\", id: \"<uuid>\"}}
render_sheet {sheet: {type: \"board\", id: \"<uuid>\", layers: [\"B.Cu\", \"Edge.Cuts\"]}, area: {min: [0, 0], max: \
[20, 15]}}
render_sheet {sheet: {type: \"drawing\", id: \"<uuid>\"}}
render_sheet {sheet: {type: \"footprint\", name: \"Resistor_SMD:R_0603_1608Metric\"}}";

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct RenderSheet {
    sheet: Sheet,
    area: Option<Area>,
    /// Pixels, 1 to 4096. 1024 when left out.
    width: Option<u32>,
    /// Pixels, 1 to 4096. 768 when left out.
    height: Option<u32>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Sheet {
    Circuit {
        id: CircuitId,
        /// The first page when left out.
        page: Option<PageId>,
    },
    Board {
        id: BoardId,
        layers: Option<LayerSet>,
        top: Option<Layer>,
        /// Whether to show the thin lines. On when left out.
        open_connections: Option<bool>,
    },
    Drawing {
        id: DrawingId,
    },
    Symbol {
        name: String,
        /// Of a symbol in several parts, such as one gate of four. 1 when left out.
        unit: Option<u16>,
        #[serde(default)]
        from: Origin,
    },
    Footprint {
        name: String,
        #[serde(default)]
        from: Origin,
    },
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Area {
    min: Point,
    max: Point,
}

pub fn tool() -> Tool {
    Tool::app("render_sheet", RENDER_SHEET, render_sheet).read_only()
}

fn render_sheet(tools: &AgentTools, arguments: RenderSheet) -> Outcome<ToolOutput> {
    let area = arguments.area.map(view).transpose()?;
    let project = tools.session().view();
    let mut scene = scene(&project, arguments.sheet)?;
    scene.view = area.unwrap_or(scene.view);
    let (width, height) = size(arguments.width, arguments.height);
    let png = tools.renderer().render_flat_png(&scene, width, height).map_err(errors::from_render)?;
    Ok(ToolOutput::Image { png_base64: STANDARD.encode(png) })
}

fn view(Area { min, max }: Area) -> Outcome<View> {
    if min.x < max.x && min.y < max.y {
        Ok(View { min: min.mm(), max: max.mm() })
    } else {
        Err(errors::invalid("area: max must lie above min and to the right of it"))
    }
}

fn scene(project: &ProjectView<'_>, sheet: Sheet) -> Outcome<FlatScene> {
    let request = match sheet {
        Sheet::Circuit { id, page } => {
            let state = project.circuit(id)?;
            let first = || state.circuit.pages.first().map(|page| page.id);
            let page = page.or_else(first).ok_or_else(|| errors::error("NOT_FOUND", "the schematic has no page"))?;
            SceneRequest::Page { circuit: id, page }
        }
        Sheet::Board { id, layers, top, open_connections } => {
            let printed = [Layer::Print(Side::Front), Layer::Print(Side::Back), Layer::Edge];
            let usual = LayerSet::ALL_COPPER.and(printed.into_iter().collect());
            let view = BoardView {
                layers: layers.unwrap_or(usual),
                top: Some(top.unwrap_or(Layer::Copper(CopperLayer::FRONT))),
                open_connections: open_connections.unwrap_or(true),
            };
            SceneRequest::Board { board: id, view }
        }
        Sheet::Drawing { id } => return Ok(project.drawing_scene(id)?),
        Sheet::Symbol { name, unit, from } => return symbol(project, &name, unit.unwrap_or(1), from),
        Sheet::Footprint { name, from } => return footprint(project, &name, from),
    };
    Ok(project.settled_scene(&request)?)
}

fn symbol(project: &ProjectView<'_>, name: &str, unit: u16, from: Origin) -> Outcome<FlatScene> {
    let symbol = library::symbol(project, name, from)?;
    let units = symbol.units.len();
    if !(1..=units).contains(&usize::from(unit)) {
        return Err(errors::error(
            "NOT_FOUND",
            format!("the symbol has no unit {unit}, its units go from 1 to {units}"),
        ));
    }
    Ok(match from {
        Origin::Library => {
            let picture = PartPicture::Symbol { unit, turn: Turn::default(), mirrored: false };
            project.library_scene(&library::library_name(name)?, picture)?
        }
        Origin::Project => project.project_part_scene(ProjectPart::Symbol { symbol: symbol.id }, unit)?,
    })
}

fn footprint(project: &ProjectView<'_>, name: &str, from: Origin) -> Outcome<FlatScene> {
    Ok(match from {
        Origin::Library => project.library_scene(&library::library_name(name)?, PartPicture::Footprint)?,
        Origin::Project => {
            let footprint = library::footprint(project, name, from)?.id;
            project.project_part_scene(ProjectPart::Footprint { footprint }, 1)?
        }
    })
}
