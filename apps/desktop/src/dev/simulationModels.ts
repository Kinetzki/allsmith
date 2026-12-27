import type {
  CircuitEdit,
  Command,
  Component,
  ComponentSimulation,
  DataSheetKind,
  GivenModel,
  ModelInFile,
  ModelSource,
  NamedPin,
  PickedModels,
  Project,
  Role,
  SimulatedPart,
  SimulationModel,
  Unit,
  UnmatchedPins,
} from "../shared/contract";
import { newId } from "../shared/model/ids";
import { parseQuantity } from "../shared/units/quantity";
import type { FakeSession } from "./fakeSession";
import { find } from "./lists";
import { refusal } from "./refusal";

/** What the window sends to give components a model. */
export interface WantedModel {
  circuit: string;
  components: string[];
  source: ModelSource;
  pins: Record<string, string | null>[] | null;
}

// A glob, because the Rust tests write the file: without it the window still builds.
const [DATA_SHEETS = []] = Object.values(
  import.meta.glob<DataSheetKind[]>("../generated/samples/dataSheets.json", { eager: true, import: "default" }),
);
const BY_VALUE: Record<string, Unit> = { R: "Ω", C: "F", L: "H" };
const NOTHING_INSIDE = ["J", "P", "TP", "H", "MH", "FID"];

/** Tells how components are simulated and gives them models, roughly as the app does. */
export class FakeModels {
  /** What the user picks in the dialog for a file. Nothing when they cancel it. */
  picked: PickedModels | null = null;
  readonly dataSheets = DATA_SHEETS;

  constructor(private readonly session: FakeSession) {}

  partsOf(circuit: string): SimulatedPart[] {
    const { project } = this.session;
    return find(project.circuits, circuit).components.map((component) => {
      const { id, reference } = component;
      return { component: id, reference, ...roleOf(project, component) };
    });
  }

  give({ circuit: id, components, source, pins }: WantedModel): GivenModel {
    const { project } = this.session;
    const circuit = find(project.circuits, id);
    const receivers = components.map((component) => find(circuit.components, component));
    const model = this.modelFrom(source, receivers[0]);
    const notes = source.type === "file" ? this.inFile(source.entry).notes : [];
    const isNew = !project.simulation_models.includes(model);
    const edits = receivers.map((component): CircuitEdit => {
      const copies = pins?.map(withoutOpen) ?? [this.pairsFor(model, component, notes)];
      const simulation = { type: "model" as const, model: model.id, copies };
      return { type: "set_simulation", components: [component.id], simulation };
    });
    const commands: Command[] = [{ type: "edit_circuit", circuit: id, edits }];
    if (isNew) commands.unshift({ type: "add_simulation_model", simulation_model: model });
    const outcome = this.session.change("user", commands, isNew ? "Add simulation model" : "Set simulation model");
    return { outcome, model: model.id, components, left_out: [], refused: [] };
  }

  private modelFrom(source: ModelSource, first: Component | undefined): SimulationModel {
    const known = this.session.project.simulation_models;
    switch (source.type) {
      case "project":
        return find(known, source.model);
      case "data_sheet": {
        const name = source.name ?? (first?.value || first?.reference || "");
        return { id: newId(), name, behavior: { origin: "data_sheet", ...source.values } };
      }
      case "file": {
        const { path, entry, values } = source;
        const { name, pins } = this.inFile(entry);
        const file = path.slice(path.lastIndexOf("\\") + 1);
        return { id: newId(), name, behavior: { origin: "file", file, entry: name, pins, values, lines: [] } };
      }
      case "text":
        throw new Error("The window sends no texts.");
    }
  }

  private inFile(entry: string | null): ModelInFile {
    const models = this.picked?.models.models ?? [];
    return find(models.map((one) => ({ ...one, id: one.name })), entry ?? "");
  }

  /** Refused unless each pin on both sides has a partner. */
  private pairsFor(model: SimulationModel, component: Component, notes: string[]): Record<string, string> {
    const wanted = this.pinsOf(model);
    const own = pinsOn(this.session.project, component);
    const clear = clearPairs(wanted, own, model.behavior.origin === "data_sheet");
    if (Object.keys(clear).length === wanted.length && wanted.length === own.length) return clear;
    const { reference } = component;
    const details: UnmatchedPins = {
      model: model.name,
      model_pins: wanted,
      component: reference,
      component_pins: own,
      clear: [clear],
      notes,
    };
    const message = `nobody can tell which pin of ${reference} is which pin of the model ${model.name}`;
    throw refusal("PINS_UNMATCHED", message, details);
  }

  private pinsOf({ behavior }: SimulationModel): string[] {
    if (behavior.origin !== "data_sheet") return behavior.pins;
    return [...(this.dataSheets.find(({ kind }) => kind === behavior.kind)?.pins ?? [])];
  }
}

const isSame = (one: string, other: string) => one.trim().toLowerCase() === other.trim().toLowerCase();

/** A model stays, and remembers for which value it was chosen unless it fits the new one as well (A456). */
export function setValue({ simulation_models }: Project, component: Component, value: string): void {
  const { simulation, value: before } = component;
  component.value = value;
  if (simulation?.type !== "model" || isSame(before, value)) return;
  const { for_value = before.trim(), ...given } = simulation;
  const { name, behavior } = find(simulation_models, simulation.model);
  const fits = !for_value || behavior.origin === "generic" || [for_value, name].some((one) => isSame(one, value));
  component.simulation = fits ? given : { ...given, for_value };
}

/** Belongs to the value of that moment, also when it is the same model once more. */
export const asGiven = (simulation: ComponentSimulation | null): ComponentSimulation | null =>
  simulation?.type === "model" ? { type: "model", model: simulation.model, copies: simulation.copies } : simulation;

function roleOf(project: Project, { fitted, simulation, symbol, value }: Component): Role {
  if (!fitted || simulation?.type === "left_out") return { role: "nothing_to_simulate" };
  if (simulation) {
    const isThere = project.simulation_models.some(({ id }) => id === simulation.model);
    return isThere ? { role: "model" } : { role: "left_out", reason: "no_model" };
  }
  const { prefix = "" } = project.symbols.find(({ id }) => id === symbol) ?? {};
  if (NOTHING_INSIDE.includes(prefix)) return { role: "nothing_to_simulate" };
  const unit = BY_VALUE[prefix];
  if (!unit) return { role: "left_out", reason: "no_model" };
  const read = parseQuantity(value, unit);
  return read.ok ? { role: "value", value: read.value, unit } : { role: "left_out", reason: "value_unreadable" };
}

function pinsOn({ symbols }: Project, { symbol }: Component): NamedPin[] {
  const pins = symbols.find(({ id }) => id === symbol)?.units.flatMap((unit) => unit.pins) ?? [];
  return [...new Map(pins.map(({ number, name }) => [number, { number, name }])).values()];
}

/** A manufacturer counts the pins of a model in an order of its own, so numbers say nothing then (A355). */
const clearPairs = (wanted: string[], own: NamedPin[], isByNumber: boolean): Record<string, string> =>
  Object.fromEntries(
    wanted.flatMap((name) => {
      const isSameName = (pin: NamedPin) => !/^\d+$/.test(name) && pin.name.toLowerCase() === name.toLowerCase();
      const found = own.filter((pin) => (isByNumber && pin.number === name) || isSameName(pin));
      return found.length === 1 && found[0] ? [[name, found[0].number]] : [];
    }),
  );

const withoutOpen = (stated: Record<string, string | null>): Record<string, string> =>
  Object.fromEntries(Object.entries(stated).filter((pair): pair is [string, string] => pair[1] !== null));
