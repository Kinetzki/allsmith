//! What an agent sees of a schematic.

use std::sync::Arc;

use allsmith_doc_model::{CircuitId, Project};
use allsmith_electronics_model::{
    Behavior, Caption, Component, ComponentSimulation, LibraryRef, NetName, Page, Pin, PinUse, Presence, SavedSetup,
    SimulationModel, TextPlace, same_reference,
};
use allsmith_electronics_state::{CircuitState, NetPin, PageItem};
use allsmith_session::ProjectView;
use allsmith_simulation_jobs::{Role, SimulatedPart, roles};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::{pages, tool::Outcome};

pub const GET_CIRCUIT: &str = "\
Shows a schematic and the current `revision`. `list` selects what to show:
- components (when left out): reference, value, symbol, footprint, places, and the net of every pin by its number. null \
is a pin that nothing connects, `unused` lists the ones left open on purpose. `fitted`, \
`on_board`, `in_bill` (of materials) and `in_placement` (list) only stand there when they are false, `fields` when \
there are some.
- pins: number, name, electrical kind and net of each.
- nets: the pins of each. `named` is false when nobody gave the net a name.
- wires, labels, supplies, texts: what is drawn on the pages. `item` is the name that edits take. The texts with \
`which` belong to components.
- test_setups: what simulate_circuit can start with as `saved_setup`.
- models: the simulation models of the project, with those `components` of the circuit that have them. `origin` is \
`file`, `data_sheet`, or `generic` for one that is only typical. `left_out` lists components that need one.

`of` narrows components and pins to one reference, nets, labels and supplies to one net, wires to one page, and texts \
to a page or a reference. A long list goes on with `start` set to the `next_start` of the reply.

Example: get_circuit {circuit: \"<uuid>\", list: \"pins\", of: \"R1\"}";

#[derive(Clone, Copy, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum List {
    #[default]
    Components,
    Pins,
    Nets,
    Wires,
    Labels,
    Supplies,
    Texts,
    TestSetups,
    Models,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetCircuit {
    circuit: CircuitId,
    #[serde(default)]
    list: List,
    /// Such as `R1` for components, `GND` for nets or `Page 1` for wires.
    of: Option<String>,
    #[serde(default)]
    start: usize,
}

pub fn get_circuit(view: &ProjectView<'_>, arguments: GetCircuit) -> Outcome {
    let (snapshot, state) = (view.snapshot(), view.circuit(arguments.circuit)?);
    let sheet = Sheet { project: &snapshot.project, state: &state };
    let circuit = &state.circuit;
    let pages = circuit.pages.iter().map(|page| json!({ "id": page.id, "name": page.name, "size": page.size }));
    let mut reply = json!({
        "revision": snapshot.revision,
        "id": circuit.id,
        "name": circuit.name,
        "pages": pages.collect::<Vec<_>>(),
    });
    let of = arguments.of.as_deref();
    let is_wanted = |component: &&Arc<Component>| of.is_none_or(|of| same_reference(of, &component.reference));
    let components = circuit.components.iter().filter(is_wanted);
    let (name, items): (_, Vec<Value>) = match arguments.list {
        List::Components => ("components", components.map(|component| sheet.component(component)).collect()),
        List::Pins => ("pins", components.flat_map(|component| sheet.pins(component)).collect()),
        List::Nets => ("nets", sheet.nets(of.map(NetName::new).as_ref())),
        List::Wires => ("wires", wires(&circuit.pages, of)),
        List::Labels => ("labels", labels(&circuit.pages, of)),
        List::Supplies => ("supplies", sheet.supplies(of)),
        List::Texts => ("texts", sheet.texts(of)),
        List::TestSetups => ("test_setups", circuit.test_setups.iter().map(|saved| test_setup(saved)).collect()),
        List::Models => {
            reply["left_out"] = pages::first_if_any(&without_model(&state))?;
            ("models", sheet.models())
        }
    };
    pages::add(&mut reply, name, items, arguments.start);
    Ok(reply)
}

pub struct Sheet<'a> {
    pub project: &'a Project,
    pub state: &'a CircuitState,
}

impl Sheet<'_> {
    pub fn component(&self, component: &Component) -> Value {
        let symbol = self.state.symbol_of(component);
        let footprint = component.footprint.and_then(|id| self.project.catalog().footprint(id).ok());
        let numbers = symbol.into_iter().flat_map(|symbol| symbol.pins()).map(|pin| &pin.number);
        let pins: Map<String, Value> =
            numbers.map(|number| (number.clone(), json!(self.net_of(component, number)))).collect();
        let places = component.units.iter().map(|unit| {
            let page = self.state.circuit.page(unit.page).map(|page| &page.name);
            json!({ "unit": unit.unit, "page": page, "at": unit.at, "turn": unit.turn, "mirrored": unit.mirrored })
        });
        let mut shown = json!({
            "reference": component.reference,
            "value": component.value,
            "symbol": symbol.map(|symbol| shown_name(symbol.source.as_ref(), &symbol.name)),
            "footprint": footprint.map(|footprint| shown_name(footprint.source.as_ref(), &footprint.name)),
            "places": places.collect::<Vec<_>>(),
            "pins": pins,
        });
        let unused = component.pins.iter().filter(|(_, used)| **used == PinUse::Unused).map(|(number, _)| number);
        let unused: Vec<_> = unused.collect();
        if !unused.is_empty() {
            shown["unused"] = json!(unused);
        }
        show_absence(&mut shown, component.fitted, component.presence);
        if !component.fields.is_empty() {
            shown["fields"] = json!(component.fields);
        }
        shown
    }

    fn pins(&self, component: &Component) -> Vec<Value> {
        let pins = self.state.symbol_of(component).into_iter().flat_map(|symbol| symbol.pins());
        let show = |pin: &Pin| {
            json!({
                "pin": format!("{}.{}", component.reference, pin.number),
                "name": pin.name,
                "kind": pin.kind,
                "net": self.net_of(component, &pin.number),
            })
        };
        pins.map(show).collect()
    }

    fn nets(&self, of: Option<&NetName>) -> Vec<Value> {
        let nets = self.state.netlist.nets().iter().filter(|net| of.is_none_or(|of| *of == net.name));
        let reference = |pin: &NetPin| {
            let component = self.state.circuit.component(pin.component);
            component.map(|component| format!("{}.{}", component.reference, pin.number))
        };
        let shown = nets.map(|net| {
            let pins: Vec<_> = net.pins.iter().filter_map(reference).collect();
            json!({ "net": net.name, "named": net.is_named, "pins": pins })
        });
        shown.collect()
    }

    fn models(&self) -> Vec<Value> {
        let has = |component: &Component, model: &SimulationModel| matches!(&component.simulation, Some(ComponentSimulation::Model { model: id, .. }) if *id == model.id);
        let show = |model: &Arc<SimulationModel>| {
            let components = self.state.circuit.components.iter().filter(|component| has(component, model));
            let mut shown = json!({
                "id": model.id,
                "name": model.name,
                "origin": model.behavior.origin(),
                "pins": model.pins(),
                "components": components.map(|component| &component.reference).collect::<Vec<_>>(),
            });
            match &model.behavior {
                Behavior::DataSheet(values) => shown["values"] = json!(values),
                Behavior::File(text) | Behavior::Generic(text) => {
                    shown["entry"] = json!(text.entry);
                    shown["file"] = json!(text.file);
                    shown["values"] = json!(text.values);
                }
            }
            shown
        };
        self.project.simulation_models.iter().map(show).collect()
    }

    fn net_of(&self, component: &Component, number: &str) -> Option<&NetName> {
        self.state.netlist.net_at(component.id, number).map(|net| &net.name)
    }

    /// Those that stand for themselves, and then what components show.
    fn texts(&self, of: Option<&str>) -> Vec<Value> {
        let pages = &self.state.circuit.pages;
        let alone = on_pages(pages, of).flat_map(|page| page.texts.iter().map(move |text| (page, text)));
        let alone = alone.map(|(page, text)| written(&PageItem::Text(text.id), page, &text.place, &text.text));
        let captions = self.state.circuit.components.iter().flat_map(|component| self.captions(component, of));
        alone.chain(captions).collect()
    }

    /// In the words of `place_text`. `of` is a page or the reference of the component.
    fn captions(&self, component: &Component, of: Option<&str>) -> Vec<Value> {
        let Some(symbol) = self.state.symbol_of(component) else { return Vec::new() };
        let is_named = of.is_some_and(|of| same_reference(of, &component.reference));
        let pages = on_pages(&self.state.circuit.pages, of.filter(|_| !is_named));
        let units = pages
            .flat_map(|page| component.units.iter().filter(|unit| unit.page == page.id).map(move |unit| (page, unit)));
        let shown = units.flat_map(|(page, unit)| {
            Caption::ALL.map(|caption| {
                let place = unit.caption(caption, symbol).on_page(&unit.frame(), unit.turn).upright();
                let item = PageItem::Caption { caption, component: component.id, unit: unit.unit };
                let words = caption.of(&component.reference, &component.value);
                let mut shown = written(&item, page, &place, words);
                shown["component"] = json!(component.reference);
                shown["unit"] = json!(unit.unit);
                shown["which"] = json!(caption);
                shown
            })
        });
        shown.collect()
    }

    fn supplies(&self, of: Option<&str>) -> Vec<Value> {
        let supplies =
            self.state.circuit.pages.iter().flat_map(|page| page.supplies.iter().map(move |one| (page, one)));
        let shown = supplies.filter(|(_, supply)| is_net(of, &supply.net)).map(|(page, supply)| {
            let symbol = self.project.catalog().symbol(supply.symbol).ok();
            json!({
                "item": PageItem::Supply(supply.id).to_string(),
                "page": page.name,
                "symbol": symbol.map(|symbol| shown_name(symbol.source.as_ref(), &symbol.name)),
                "net": supply.net,
                "at": supply.at,
                "turn": supply.turn,
                "mirrored": supply.mirrored,
            })
        });
        shown.collect()
    }
}

fn test_setup(saved: &SavedSetup) -> Value {
    json!({ "id": saved.id, "name": saved.name, "setup": saved.setup })
}

/// Whatever the test setup is.
fn without_model(state: &CircuitState) -> Vec<Value> {
    let show = |part: SimulatedPart| match part.role {
        Role::LeftOut { reason } => Some(json!({ "reference": part.part.reference, "reason": reason })),
        Role::Value { .. } | Role::Model | Role::NothingToSimulate => None,
    };
    roles(state).into_iter().filter_map(show).collect()
}

/// Only what is unusual, because this is the same for almost every component.
pub fn show_absence(shown: &mut Value, is_fitted: bool, presence: Presence) {
    let Presence { on_board, in_bill, in_placement } = presence;
    let places = [("fitted", is_fitted), ("on_board", on_board), ("in_bill", in_bill), ("in_placement", in_placement)];
    for (name, _) in places.into_iter().filter(|(_, is_there)| !is_there) {
        shown[name] = json!(false);
    }
}

/// The name that search_library knows, if it came from there.
pub fn shown_name(source: Option<&LibraryRef>, name: &str) -> String {
    source.map_or_else(|| name.to_owned(), LibraryRef::to_string)
}

fn wires(pages: &[Arc<Page>], of: Option<&str>) -> Vec<Value> {
    let wires = on_pages(pages, of).flat_map(|page| page.wires.iter().map(move |wire| (page, wire)));
    let shown = wires.map(|(page, wire)| {
        json!({ "item": PageItem::Wire(wire.id).to_string(), "page": page.name, "from": wire.from, "to": wire.to })
    });
    shown.collect()
}

fn labels(pages: &[Arc<Page>], of: Option<&str>) -> Vec<Value> {
    let labels = pages.iter().flat_map(|page| page.labels.iter().map(move |label| (page, label)));
    let shown = labels.filter(|(_, label)| is_net(of, &label.net)).map(|(page, label)| {
        json!({
            "item": PageItem::Label(label.id).to_string(),
            "page": page.name,
            "net": label.net,
            "at": label.at,
            "turn": label.turn,
        })
    });
    shown.collect()
}

fn written(item: &PageItem, page: &Page, place: &TextPlace, words: &str) -> Value {
    let mut shown = json!({
        "item": item.to_string(),
        "page": page.name,
        "text": words,
        "at": place.at,
        "angle": place.angle,
        "size": place.style.size.height,
    });
    if place.hidden {
        shown["hidden"] = json!(true);
    }
    shown
}

fn is_net(wanted: Option<&str>, net: &NetName) -> bool {
    wanted.is_none_or(|wanted| net.as_str() == wanted.trim())
}

/// By name or id.
fn on_pages<'a>(pages: &'a [Arc<Page>], of: Option<&'a str>) -> impl Iterator<Item = &'a Page> {
    let is_wanted = move |page: &&Arc<Page>| of.is_none_or(|of| page.name == of || page.id.to_string() == of);
    pages.iter().filter(is_wanted).map(Arc::as_ref)
}
