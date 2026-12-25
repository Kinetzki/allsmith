use allsmith_doc_model::{BoardId, CircuitId, PageId};
use allsmith_electronics_model::{CopperLayer, Layer, LayerSet, Point, Side};
use allsmith_flat_scene::View;
use allsmith_session::{BoardView, ProjectView, SceneRequest};
use base64::{Engine, engine::general_purpose::STANDARD};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::size;
use crate::{
    AgentTools, ToolOutput, errors,
    tool::{Outcome, Tool},
};

const RENDER_SHEET: &str = "\
Returns a PNG picture of a schematic page or a board as it is now. Use it to check that nothing covers something else.

A board is seen from the front, also what lies on its back. All copper, the printed texts and the edge are shown, with \
the front copper on top. `layers` chooses others by KiCad's names, where *.Cu stands for all copper layers and *.Mask \
for both sides, and `top` the one above all others. Thin lines are connections that still need a track.

`area` shows only a part, with its lower left and upper right corner in millimetres.

Examples: render_sheet {sheet: {type: \"circuit\", id: \"<uuid>\"}}
render_sheet {sheet: {type: \"board\", id: \"<uuid>\", layers: [\"B.Cu\", \"Edge.Cuts\"]}, area: {min: [0, 0], max: \
[20, 15]}}";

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
    let mut scene = project.settled_scene(&request(&project, arguments.sheet)?)?;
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

fn request(project: &ProjectView<'_>, sheet: Sheet) -> Outcome<SceneRequest> {
    Ok(match sheet {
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
    })
}
