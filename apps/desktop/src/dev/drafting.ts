import type {
  ChangedItem,
  Circuit,
  CircuitStep,
  Component,
  NewComponent,
  Point,
  Project,
  TextPlace,
  Turn,
  Wire,
} from "../shared/contract";
import { placedAt } from "../shared/model/captions";
import { emptyPage } from "../shared/model/emptyPage";
import { newId } from "../shared/model/ids";
import { captionOf, captionsAmong, fromPage, placeText } from "./captions";
import { copyItems } from "./duplicating";
import { withBoards } from "./electronics";
import { footprintFrom, symbolFrom } from "./library";
import { find, without } from "./lists";
import { checkNames, placed, renameNet, rounded } from "./nets";
import { freeReference, renumbered } from "./numbering";
import { refusal } from "./refusal";
import { setValue } from "./simulationModels";

type Step<T extends CircuitStep["type"]> = Extract<CircuitStep, { type: T }>;

const LARGEST_PAGE = 2000;
const NAME_SIZE = 1.27;
const PEN = 0.1524;
/** Where copies go when nobody says it. The app looks for a free place. */
const BELOW: Point = [0, -25.4];

/**
 * Changes a circuit about as the app does it: enough to see the result in lists and details. Wires do not follow
 * what is moved, and whatever comes without a place gets none.
 */
export function draft(project: Project, id: string, steps: CircuitStep[]): ChangedItem[] {
  const circuit = find(project.circuits, id);
  for (const step of steps) take(project, circuit, step);
  return withBoards(project, id);
}

function take(project: Project, circuit: Circuit, step: CircuitStep): void {
  const page = "page" in step && step.page ? find(circuit.pages, step.page) : undefined;
  switch (step.type) {
    case "add_components":
      circuit.components.push(...step.components.map((added) => newComponent(project, circuit, added)));
      return;
    case "change_component":
      return changeComponent(project, circuit, step);
    case "delete_components": {
      const gone = step.components.map((name) => componentOf(circuit, name));
      circuit.components = circuit.components.filter((component) => !gone.includes(component));
      return;
    }
    case "place":
      return placeUnit(circuit, step);
    case "move":
      return move(project, circuit, step);
    case "duplicate": {
      const { by = BELOW, around = null, page: target, ...others } = step;
      const items = copyItems(circuit, step.items, target);
      return move(project, circuit, { ...others, type: "move", items, by, around });
    }
    case "renumber": {
      const only = step.components?.map((name) => componentOf(circuit, name).id) ?? null;
      const names = renumbered(circuit, step.order, only);
      for (const { component, to } of names) componentOf(circuit, component).reference = to;
      return;
    }
    case "place_text":
      return placeText(project, componentOf(circuit, step.component), step);
    case "connect":
      for (const [component, number] of pinsOf(circuit, step.pins)) {
        component.pins[number] = { type: "net", net: step.net, length: 2.54 };
      }
      return;
    case "disconnect":
      for (const [component, number] of pinsOf(circuit, step.pins)) delete component.pins[number];
      return;
    case "leave_open":
      for (const [component, number] of pinsOf(circuit, step.pins)) component.pins[number] = { type: "unused" };
      return;
    case "rename_net":
      return renameNet(circuit, step);
    case "add_page":
      circuit.pages.push(emptyPage(step.name ?? `Page ${circuit.pages.length + 1}`, step.size ?? circuit.pages.at(-1)?.size));
      return;
    case "change_page":
      if (step.size?.some((side) => side <= 0 || side > LARGEST_PAGE)) {
        const [field, reason] = ["steps[0].size", `must be above 0 and at most ${LARGEST_PAGE} mm`];
        throw refusal("INVALID_ARGS", `invalid value for ${field}: ${reason}`, { field });
      }
      Object.assign(page ?? {}, { name: step.name ?? page?.name, size: step.size ?? page?.size });
      return;
    case "delete_page":
      if (circuit.pages.length === 1) throw refusal("INVALID_ARGS", "a schematic needs at least one page");
      circuit.pages = without(circuit.pages, step.page);
      for (const component of circuit.components) {
        component.units = component.units.filter((place) => place.page !== step.page);
      }
      circuit.components = circuit.components.filter(({ units }) => units.length > 0);
      return;
    case "add_wires": {
      const wires = step.wires.flatMap(segments);
      page?.wires.push(...wires);
      return checkNames(project, circuit, page, wires.map(({ from }) => from));
    }
    case "add_labels":
      page?.labels.push(...step.labels.map((label) => ({ id: newId(), ...label })));
      return checkNames(project, circuit, page, step.labels.map(({ at }) => at));
    case "add_supplies":
      for (const { symbol: name, net, ...stand } of step.supplies) {
        const symbol = symbolFrom(project, name);
        page?.supplies.push({ id: newId(), symbol: symbol.id, net: net ?? symbol.value, ...stand });
        checkNames(project, circuit, page, [placed(stand, symbol.units[0]?.pins[0]?.at ?? [0, 0])]);
      }
      return;
    case "add_texts":
      page?.texts.push(...step.texts.map(({ text, at, turn, size }) => ({ id: newId(), text, place: textAt(at, turn, size) })));
      return;
    case "delete":
      return remove(project, circuit, step);
  }
}

function placeUnit(circuit: Circuit, { component: name, unit, page, at, turn, mirrored }: Step<"place">): void {
  const component = componentOf(circuit, name);
  const before = component.units.find((place) => place.unit === unit);
  const others = component.units.filter((place) => place !== before);
  const next = {
    unit,
    page: page ?? before?.page ?? circuit.pages[0]?.id ?? "",
    at: at ?? before?.at ?? [0, 0],
    turn: turn ?? before?.turn ?? 0,
    mirrored: mirrored ?? before?.mirrored ?? false,
    reference_text: before?.reference_text ?? null,
    value_text: before?.value_text ?? null,
  };
  component.units = [...others, next];
}

function newComponent(project: Project, circuit: Circuit, added: NewComponent): Component {
  const symbol = symbolFrom(project, added.symbol);
  const footprint = added.footprint ?? symbol.footprint;
  const { page, at, turn, mirrored, unit } = added;
  const stands = page !== null && at !== null;
  return {
    id: newId(),
    reference: added.reference ?? freeReference(circuit.components, symbol.prefix),
    value: added.value ?? symbol.value,
    symbol: symbol.id,
    footprint: footprint ? footprintFrom(project, footprint).id : null,
    units: stands ? [{ unit, page, at, turn, mirrored, reference_text: null, value_text: null }] : [],
    pins: {},
    fitted: true,
    presence: symbol.presence,
    fields: {},
    simulation: null,
  };
}

function changeComponent(project: Project, circuit: Circuit, step: Step<"change_component">): void {
  const component = componentOf(circuit, step.component);
  const { reference, value, footprint, fitted, on_board, in_bill, in_placement, fields = {} } = step;
  if (reference !== undefined && circuit.components.some((other) => other !== component && other.reference === reference)) {
    throw refusal("REFERENCE_TAKEN", `edits[0].reference: ${reference} is taken already`, { field: "edits[0].reference" });
  }
  component.reference = reference ?? component.reference;
  if (value !== undefined) setValue(project, component, value);
  if (footprint !== undefined) component.footprint = footprintFrom(project, footprint).id;
  component.fitted = fitted ?? component.fitted;
  component.presence = {
    on_board: on_board ?? component.presence.on_board,
    in_bill: in_bill ?? component.presence.in_bill,
    in_placement: in_placement ?? component.presence.in_placement,
  };
  for (const [name, content] of Object.entries(fields)) {
    if (content === null) delete component.fields[name];
    else component.fields[name] = content;
  }
}

function move(project: Project, circuit: Circuit, { items, by, turn, mirrored, around }: Step<"move">): void {
  const at = around ?? [0, 0];
  const to = (place: Point) =>
    placed({ at: [at[0] + by[0], at[1] + by[1]], turn, mirrored }, [place[0] - at[0], place[1] - at[1]]);
  const isMeant = (type: string, id: string) => items.includes(`${type}:${id}`);
  const stand = <T extends { at: Point; turn: number; mirrored: boolean }>(one: T) =>
    Object.assign(one, {
      at: to(one.at),
      turn: ((one.turn + (one.mirrored ? -turn : turn)) + 360) % 360,
      mirrored: one.mirrored !== mirrored,
    });
  for (const { component, unit, caption } of captionsAmong(circuit, items)) {
    const text = captionOf(project, component, unit, caption);
    const angle = (text.angle + (unit.mirrored ? -turn : turn) + 360) % 360;
    Object.assign(unit, placedAt(caption, { ...text, at: fromPage(unit, to(placed(unit, text.at))), angle }));
  }
  for (const { id, units } of circuit.components) {
    for (const place of units) if (isMeant("unit", `${id}:${place.unit}`)) stand(place);
  }
  for (const { wires, labels, supplies, texts } of circuit.pages) {
    for (const wire of wires) if (isMeant("wire", wire.id)) Object.assign(wire, { from: to(wire.from), to: to(wire.to) });
    for (const label of labels) if (isMeant("label", label.id)) label.at = to(label.at);
    for (const supply of supplies) if (isMeant("supply", supply.id)) stand(supply);
    for (const text of texts) if (isMeant("text", text.id)) text.place.at = to(text.place.at);
  }
}

function remove(project: Project, circuit: Circuit, { items }: Step<"delete">): void {
  const isKept = (type: string) => ({ id }: { id: string }) => !items.includes(`${type}:${id}`);
  for (const { component, unit, caption } of captionsAmong(circuit, items)) {
    Object.assign(unit, placedAt(caption, { ...captionOf(project, component, unit, caption), hidden: true }));
  }
  for (const component of circuit.components) {
    component.units = component.units.filter(({ unit }) => !items.includes(`unit:${component.id}:${unit}`));
  }
  const isWhole = ({ id }: Component) => !items.some((item) => item.startsWith(`unit:${id}:`));
  circuit.components = circuit.components.filter((component) => isWhole(component) || component.units.length > 0);
  for (const page of circuit.pages) {
    page.wires = page.wires.filter(isKept("wire"));
    page.labels = page.labels.filter(isKept("label"));
    page.supplies = page.supplies.filter(isKept("supply"));
    page.texts = page.texts.filter(isKept("text"));
  }
}

export function componentOf({ components }: Circuit, name: string): Component {
  const component = components.find(({ id, reference }) => id === name || reference === name);
  if (!component) throw refusal("NOT_FOUND", `there is no component ${name}`);
  return component;
}

const pinsOf = (circuit: Circuit, names: string[]): [Component, string][] =>
  names.map((name) => {
    const dot = name.indexOf(".");
    return [componentOf(circuit, name.slice(0, dot)), name.slice(dot + 1)];
  });

const segments = (points: Point[]): Wire[] =>
  points.slice(1).map((to, index) => ({ id: newId(), from: points[index] ?? to, to }));

/** Reads to the right or upwards, wherever it runs. */
function textAt(at: Point, turn: Turn, size: number | null): TextPlace {
  const height = size ?? NAME_SIZE;
  return {
    at: [rounded(at[0]), rounded(at[1])],
    angle: turn % 180,
    style: {
      size: [height, height],
      pen: Math.min(PEN, height / 4),
      italic: false,
      horizontal: turn >= 180 ? "right" : "left",
      vertical: "center",
    },
    hidden: false,
  };
}
