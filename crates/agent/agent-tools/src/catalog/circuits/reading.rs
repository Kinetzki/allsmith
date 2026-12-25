//! What an agent sees of a schematic.

use std::sync::Arc;

use allsmith_doc_model::{CircuitId, Project};
use allsmith_electronics_model::{Component, LibraryRef, NetName, Page, Pin, PinUse, same_reference};
use allsmith_electronics_state::{CircuitState, NetPin, PageItem};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::{pages, tool::Outcome, workspace::Workspace};

pub const GET_CIRCUIT: &str = "\
Shows a schematic and the current `revision`. `list` selects what to show:
- components (when left out): reference, value, symbol, footprint, places, and the net of every pin by its number. null \
is a pin that nothing connects, `unused` lists the ones left open on purpose. `fitted` and `fields` only stand there \
when they say something.
- pins: number, name, electrical kind and net of each.
- nets: the pins of each. `named` is false when nobody gave the net a name.
- wires, labels, supplies, texts: what is drawn on the pages. `item` is the name that edits take.

`of` narrows components and pins to one reference, nets, labels and supplies to one net, wires and texts to one page. A \
long list goes on with `start` set to the `next_start` of the reply.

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

pub fn get_circuit(workspace: &mut dyn Workspace, arguments: GetCircuit) -> Outcome {
    // Read first: after a change in between, the revision must look too old and never too new.
    let snapshot = workspace.snapshot();
    let state = workspace.circuit(arguments.circuit)?;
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
        List::Texts => ("texts", texts(&circuit.pages, of)),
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
        if !component.fitted {
            shown["fitted"] = json!(false);
        }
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

    fn net_of(&self, component: &Component, number: &str) -> Option<&NetName> {
        self.state.netlist.net_at(component.id, number).map(|net| &net.name)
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

fn texts(pages: &[Arc<Page>], of: Option<&str>) -> Vec<Value> {
    let texts = on_pages(pages, of).flat_map(|page| page.texts.iter().map(move |text| (page, text)));
    let shown = texts.map(|(page, text)| {
        json!({
            "item": PageItem::Text(text.id).to_string(),
            "page": page.name,
            "text": text.text,
            "at": text.place.at,
            "angle": text.place.angle,
            "size": text.place.style.size.height,
        })
    });
    shown.collect()
}

fn is_net(wanted: Option<&str>, net: &NetName) -> bool {
    wanted.is_none_or(|wanted| net.as_str() == wanted.trim())
}

/// By name or id.
fn on_pages<'a>(pages: &'a [Arc<Page>], of: Option<&'a str>) -> impl Iterator<Item = &'a Page> {
    let is_wanted = move |page: &&Arc<Page>| of.is_none_or(|of| page.name == of || page.id.to_string() == of);
    pages.iter().filter(is_wanted).map(Arc::as_ref)
}
