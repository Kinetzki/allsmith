//! Symbols and footprints: those that no library has, and corrections of the project's copies.

use std::{collections::BTreeMap, sync::Arc};

use allsmith_doc_model::{Command, Project};
use allsmith_electronics_model::{
    Angle, Component, Footprint, FootprintEdit, FootprintId, Length, LibraryRef, PadRow, PinKind, PinRow, Point, Ratio,
    ShapeOrigin, Size, Symbol, SymbolEdit,
};
use allsmith_electronics_state::{BoardItem, FootprintOwner};
use allsmith_part_library::PartKind;
use allsmith_part_maker::DescribedPart;
use allsmith_session::{SessionError, new_own_parts};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::circuits::shown_name;
use crate::{
    ToolError, changes, errors, pages,
    tool::{Outcome, Tool},
    workspace::Workspace,
};

const DEFINE_ELECTRONIC_PART: &str = "\
Makes a symbol and a footprint from what a data sheet lists. Do this only when search_library finds nothing that fits. \
Both are called `Own:` and the name, and add_components takes them by it.

`pins`: every pin once, with `number`, `name` and electrical `kind`. `pads`: the recommended land pattern seen from \
above, in millimetres from the middle of the body, with y pointing up, so pin 1 of most packages is at the top left. \
Every pin needs a pad with its number. A pad that only holds, or a bare hole (`hole` as large as `size`), has no \
number. `body` is the outline of the body, `height` its top above the board.

Copy the numbers from the data sheet, never guess them, and tell the user to check them: a wrong pad makes a useless \
board. A list that contradicts itself is refused, naming the pin.

Example: define_electronic_part {base_revision, part: {name: \"MCP1700\", description: \"3.3 V regulator, SOT-23\", pins: \
[{number: \"1\", name: \"GND\", kind: \"power_input\"}, {number: \"2\", name: \"VOUT\", kind: \"power_output\"}, \
{number: \"3\", name: \"VIN\", kind: \"power_input\"}], body: [1.3, 2.9], height: 1.1, pads: [{number: \"1\", at: \
[-1, 0.95], size: [1.3, 0.6]}, {number: \"2\", at: [-1, -0.95], size: [1.3, 0.6]}, {number: \"3\", at: [1, 0], size: \
[1.3, 0.6]}]}}";

const EDIT_ELECTRONIC_PART: &str = "\
Corrects a symbol or footprint that the project uses. Every component with it follows, the library stays as it is. \
What you leave out of an edit stays as it was, and the edits apply together or not at all.

`name` as get_circuit and get_board show it, such as `Own:MCP1700` or `Device:R`. Edits of a symbol: `pin`, with the \
`number` that it has before the change, and `texts`. Edits of a footprint: `pad`, with its `index` in the `pads` of \
get_library_item, counted from 0, `height` and `description`. Two pins can trade their numbers in one call.

Three more edits of a footprint are for its 3D shapes, each with its `index` in the `shapes` there: `place_shape` with \
exact numbers as KiCad counts them (`offset` in mm, `rotation` in degrees, `scale`), `remove_shape`, and \
`describe_shape` with the `source` and `license` of one from a file. For a shape that stands wrong, turn_shape is \
simpler.

The reply lists the components that follow in `used_by`. Look for new problems with get_problems.

Example: edit_electronic_part {base_revision, kind: \"symbol\", name: \"Device:R\", edits: [{type: \"pin\", number: \"1\", \
new_number: \"2\"}, {type: \"pin\", number: \"2\", new_number: \"1\"}]}";

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct DefineElectronicPart {
    /// The `revision` of the last result you read.
    base_revision: u64,
    part: DescribedPart,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct EditElectronicPart {
    /// The `revision` of the last result you read.
    base_revision: u64,
    kind: PartKind,
    name: String,
    edits: Vec<PartEdit>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum PartEdit {
    Pin {
        number: String,
        new_number: Option<String>,
        name: Option<String>,
        kind: Option<PinKind>,
    },
    Texts {
        /// The letters in front of the number in references.
        prefix: Option<String>,
        /// What a new component starts with.
        value: Option<String>,
        description: Option<String>,
        datasheet: Option<String>,
    },
    Pad {
        index: usize,
        number: Option<String>,
        at: Option<Point>,
        size: Option<Size>,
        angle: Option<Angle>,
        /// `[0, 0]` for a pad without a hole.
        hole: Option<Size>,
    },
    Height {
        /// Of the tallest part above the board. Null when nobody knows it.
        height: Option<Length>,
    },
    Description {
        description: String,
    },
    PlaceShape {
        index: usize,
        offset: Option<[Length; 3]>,
        /// About x, y and z.
        rotation: Option<[Angle; 3]>,
        scale: Option<[Ratio; 3]>,
    },
    RemoveShape {
        index: usize,
    },
    DescribeShape {
        index: usize,
        /// Where the file comes from.
        source: Option<String>,
        /// What its licence allows.
        license: Option<String>,
    },
}

pub fn tools() -> Vec<Tool> {
    vec![
        Tool::design("define_electronic_part", DEFINE_ELECTRONIC_PART, define_electronic_part),
        Tool::design("edit_electronic_part", EDIT_ELECTRONIC_PART, edit_electronic_part),
    ]
}

fn define_electronic_part(workspace: &mut dyn Workspace, arguments: DefineElectronicPart) -> Outcome {
    let DefineElectronicPart { base_revision, part } = arguments;
    let (symbol, footprint) = allsmith_part_maker::make(&part).map_err(SessionError::from)?;
    let name = json!(symbol.source);
    let commands = new_own_parts(&workspace.view().snapshot().project, vec![symbol], vec![footprint])?;
    let outcome = workspace.apply(base_revision, commands)?;
    changes::describe(&workspace.view().snapshot(), &outcome, vec![("symbol", name.clone()), ("footprint", name)])
}

fn edit_electronic_part(workspace: &mut dyn Workspace, arguments: EditElectronicPart) -> Outcome {
    let EditElectronicPart { base_revision, kind, name, edits } = arguments;
    let project = Arc::clone(&workspace.view().snapshot().project);
    let (command, used_by): (Command, Vec<String>) = match kind {
        PartKind::Symbol => {
            let symbol = the_one(&project.symbols, &name, |symbol| (symbol.source.as_ref(), &symbol.name))?;
            let id = symbol.id;
            let used_by = components(&project, move |component| component.symbol == id).collect();
            (Command::EditSymbol { symbol: id, edits: symbol_edits(symbol, edits)? }, used_by)
        }
        PartKind::Footprint => {
            let footprint = footprint_called(&project, &name)?;
            let id = footprint.id;
            let command = Command::EditFootprint { footprint: id, edits: footprint_edits(footprint, edits)? };
            (command, users_of(&project, id))
        }
    };
    let outcome = workspace.apply(base_revision, vec![command])?;
    changes::describe(&workspace.view().snapshot(), &outcome, vec![("used_by", pages::first_of(&used_by)?)])
}

pub fn footprint_called<'p>(project: &'p Project, name: &str) -> Outcome<&'p Arc<Footprint>> {
    the_one(&project.footprints, name, |footprint| (footprint.source.as_ref(), &footprint.name))
}

/// As the other tools show it.
pub fn footprint_name(project: &Project, id: FootprintId) -> Outcome<String> {
    let footprint = project.catalog().footprint(id).map_err(SessionError::from)?;
    Ok(shown_name(footprint.source.as_ref(), &footprint.name))
}

/// The project's copy that is called so. The number of a second copy belongs to its name in the project only (A174).
pub fn the_one<'p, T>(
    items: &'p [Arc<T>],
    name: &str,
    names: fn(&T) -> (Option<&LibraryRef>, &str),
) -> Outcome<&'p Arc<T>> {
    let is_meant = |item: &&Arc<T>| {
        let (source, own) = names(item);
        own == name || shown_name(source, own) == name
    };
    let found: Vec<&Arc<T>> = items.iter().filter(is_meant).collect();
    match &found[..] {
        [one] => Ok(one),
        [] => Err(errors::error("NOT_FOUND", format!("the project does not use {name}"))),
        several => {
            let copies: Vec<&str> = several.iter().map(|item| names(item).1).collect();
            let copies = copies.join(", ");
            Err(errors::invalid(format!("the project has several copies of {name}. Name one of them: {copies}")))
        }
    }
}

/// Each edit together with what it leaves out, which is as the edits before it have left it.
fn symbol_edits(symbol: &Symbol, edits: Vec<PartEdit>) -> Outcome<Vec<SymbolEdit>> {
    let mut rows: BTreeMap<String, PinRow> = symbol.pins().map(|pin| (pin.number.clone(), pin.into())).collect();
    let mut texts = [&symbol.prefix, &symbol.value, &symbol.description, &symbol.datasheet].map(String::clone);
    let resolve = |edit: PartEdit| match edit {
        PartEdit::Pin { number, new_number, name, kind } => {
            let missing = || errors::error("NOT_FOUND", format!("the symbol has no pin {number}"));
            let row = rows.get_mut(&number).ok_or_else(missing)?;
            put(&mut row.number, new_number);
            put(&mut row.name, name);
            put(&mut row.kind, kind);
            let pin = row.clone();
            Ok(SymbolEdit::SetPin { number, pin })
        }
        PartEdit::Texts { prefix, value, description, datasheet } => {
            texts.iter_mut().zip([prefix, value, description, datasheet]).for_each(|(text, new)| put(text, new));
            let [prefix, value, description, datasheet] = texts.clone();
            Ok(SymbolEdit::SetTexts { prefix, value, description, datasheet })
        }
        _ => Err(errors::invalid("a symbol takes edits of the types pin and texts")),
    };
    each(edits, resolve)
}

fn footprint_edits(footprint: &Footprint, edits: Vec<PartEdit>) -> Outcome<Vec<FootprintEdit>> {
    let mut rows: Vec<PadRow> = footprint.pads.iter().map(PadRow::from).collect();
    let mut shapes = footprint.models.clone();
    let resolve = |edit: PartEdit| match edit {
        PartEdit::Pad { index, number, at, size, angle, hole } => {
            let count = rows.len();
            let missing = || errors::error("NOT_FOUND", format!("there is no pad {index}, the footprint has {count}"));
            let row = rows.get_mut(index).ok_or_else(missing)?;
            put(&mut row.number, number);
            put(&mut row.at, at);
            put(&mut row.size, size);
            put(&mut row.angle, angle);
            if let Some(hole) = hole {
                row.hole = Some(hole).filter(|hole| *hole != Size::square(Length::ZERO));
            }
            Ok(FootprintEdit::SetPad { index, pad: row.clone() })
        }
        PartEdit::Height { height } => Ok(FootprintEdit::SetHeight { height }),
        PartEdit::Description { description } => Ok(FootprintEdit::SetDescription { description }),
        PartEdit::PlaceShape { index, offset, rotation, scale } => {
            let shape = shapes.get_mut(index).ok_or_else(|| no_shape(index))?;
            put(&mut shape.offset, offset);
            put(&mut shape.rotation, rotation);
            put(&mut shape.scale, scale);
            Ok(FootprintEdit::PlaceShape { index, place: shape.place() })
        }
        PartEdit::RemoveShape { index } => {
            shapes.get(index).ok_or_else(|| no_shape(index))?;
            shapes.remove(index);
            Ok(FootprintEdit::RemoveShape { index })
        }
        PartEdit::DescribeShape { index, source: new_source, license: new_license } => {
            let shape = shapes.get_mut(index).ok_or_else(|| no_shape(index))?;
            let Some(ShapeOrigin::File { source, license }) = &mut shape.origin else {
                return Err(errors::invalid("only a 3D shape from a file has a source and a license"));
            };
            put(source, new_source);
            put(license, new_license);
            Ok(FootprintEdit::DescribeShape { index, source: source.clone(), license: license.clone() })
        }
        _ => Err(errors::invalid(
            "a footprint takes edits of the types pad, height, description, place_shape, remove_shape and describe_shape",
        )),
    };
    each(edits, resolve)
}

fn no_shape(index: usize) -> ToolError {
    errors::error("NOT_FOUND", format!("the footprint has no 3D shape {index}"))
}

fn each<T>(edits: Vec<PartEdit>, mut resolve: impl FnMut(PartEdit) -> Outcome<T>) -> Outcome<Vec<T>> {
    let edits = edits.into_iter().enumerate();
    edits.map(|(index, edit)| resolve(edit).map_err(|refused| errors::in_edit(index, refused))).collect()
}

fn put<T>(old: &mut T, new: Option<T>) {
    if let Some(new) = new {
        *old = new;
    }
}

/// The components with this footprint, and where it stands without one.
pub fn users_of(project: &Project, footprint: FootprintId) -> Vec<String> {
    let with_it = components(project, move |component| component.footprint == Some(footprint));
    with_it.chain(loose(project, footprint)).collect()
}

fn components<'p>(project: &'p Project, has_it: impl Fn(&Component) -> bool + 'p) -> impl Iterator<Item = String> + 'p {
    let all = project.circuits.iter().flat_map(|circuit| &circuit.components);
    all.filter(move |component| has_it(component)).map(|component| component.reference.clone())
}

/// Footprints without a component often have no reference.
fn loose(project: &Project, footprint: FootprintId) -> impl Iterator<Item = String> + '_ {
    let all = project.boards.iter().flat_map(|board| &board.loose);
    all.filter(move |loose| loose.footprint == footprint).map(|loose| match loose.reference.as_str() {
        "" => BoardItem::Footprint(FootprintOwner::Loose(loose.id)).to_string(),
        reference => reference.to_owned(),
    })
}
