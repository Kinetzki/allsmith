import { fireEvent, screen, within } from "@testing-library/react";

import type { FakeBackend } from "../../src/dev/fakeBackend";
import { id } from "../../src/dev/sample";
import type {
  CircuitSymbol,
  Component,
  ComponentSimulation,
  ModelInFile,
  PickedModels,
  Project,
  SimulationModel,
} from "../../src/shared/contract";
import { CIRCUIT, component, ITEMS, onPage, pin, symbol } from "./electronics";
import { click, open } from "./flat";
import { fill } from "./form";
import { settle } from "./open";

export const D1 = id(600);
export const D2 = id(601);
export const D3 = id(602);
export const J1 = id(603);
export const AMP = ITEMS.u1;
const LED_SYMBOL = id(610);
const AMP_SYMBOL = id(611);
const PLUG_SYMBOL = id(612);

export const GREEN = id(620);
export const RED = id(621);
export const LM358 = id(622);

const fromFile = (id: string, name: string, pins: string[], origin: "file" | "generic" = "file"): SimulationModel => ({
  id,
  name,
  behavior: { origin, file: `${name}.lib`, entry: name, pins, values: {}, lines: [] },
});

const redLed = (): SimulationModel => ({
  id: RED,
  name: "Red LED",
  behavior: { origin: "data_sheet", kind: "led", forward_voltage: 1.8, forward_current: 0.01 },
});

const led = (id: string, reference: string, simulation: ComponentSimulation | null = null): Component =>
  component(id, reference, {
    value: "red",
    symbol: LED_SYMBOL,
    footprint: null,
    units: [onPage(ITEMS.mainPage, 150, 100)],
    simulation,
  });

const AMP_PINS = [pin("8", "V+", 0), pin("4", "V-", 0), pin("1", "", 0), pin("2", "-", 0), pin("3", "+", 0)];
const SYMBOLS: CircuitSymbol[] = [
  symbol(LED_SYMBOL, "LED", [pin("1", "K", 3.81), pin("2", "A", -3.81)], { prefix: "D" }),
  symbol(AMP_SYMBOL, "Amplifier", AMP_PINS, { prefix: "U" }),
  symbol(PLUG_SYMBOL, "Plug", [pin("1", "", 3.81), pin("2", "", -3.81)], { prefix: "J" }),
];

export const isModel = (model: string, ...copies: Record<string, string>[]): ComponentSimulation => ({
  type: "model",
  model,
  copies,
});
export const AS_LED = { A: "2", K: "1" };

export const withModels = (project: Project): void => {
  project.simulation_models = [
    fromFile(GREEN, "Green LED", ["A", "K"], "generic"),
    redLed(),
    fromFile(LM358, "LM358", ["1", "2", "99", "50", "28"]),
  ];
};

/** Three LEDs, of which one has a model, an amplifier and a connector. */
const withParts = (project: Project): void => {
  project.symbols.push(...SYMBOLS);
  withModels(project);
  project.circuits[0]?.components.push(
    led(D1, "D1", isModel(RED, AS_LED)),
    led(D2, "D2"),
    led(D3, "D3"),
    component(AMP, "U1", {
      value: "LM358",
      symbol: AMP_SYMBOL,
      footprint: null,
      units: [onPage(ITEMS.mainPage, 170, 100)],
    }),
    component(J1, "J1", { value: "Supply", symbol: PLUG_SYMBOL, units: [onPage(ITEMS.mainPage, 190, 100)] }),
  );
};

/** Opens the details of a component in a circuit with simulation models. */
export async function openPart(part: string, prepare: (project: Project, part: Component) => void = () => undefined) {
  const opened = await open(CIRCUIT, (project) => {
    withParts(project);
    const component = project.circuits[0]?.components.find((one) => one.id === part);
    if (component) prepare(project, component);
  });
  await click(opened.renderer, `unit:${part}:1`);
  await settle();
  return opened;
}

const field = () => screen.getByLabelText<HTMLSelectElement>("Simulation");

/** What the field says: the choice, and what stands below it. */
export function shownSimulation(): [choice: string | undefined, note: string | undefined] {
  const note = document.getElementById(field().getAttribute("aria-describedby") ?? "");
  return [field().selectedOptions[0]?.text, note?.textContent.replaceAll("\u00a0", " ")];
}

/** What can be chosen, as pairs of heading and text. */
export const choicesOf = (select: HTMLSelectElement = field()): [string, string][] =>
  [...select.options].map((option) => [option.closest("optgroup")?.label ?? "", option.text]);

export async function chooseSimulation(choice: string): Promise<void> {
  fill("Simulation", choice);
  await settle();
  await settle();
}

export const dialog = (name: string | RegExp) => within(screen.getByRole("dialog", { name }));
export const dialogs = (): (string | null)[] =>
  screen.queryAllByRole("dialog").map((one) => one.querySelector("h2")?.textContent ?? null);

/** Presses the button that gives a component what was chosen, in the uppermost dialog. */
export async function use(reference: string): Promise<void> {
  const [button] = confirming(reference).slice(-1);
  if (button) fireEvent.click(button);
  await settle();
  await settle();
}

export const canUse = (reference: string): boolean => confirming(reference).at(-1)?.disabled === false;

const confirming = (reference: string) =>
  screen.getAllByRole<HTMLButtonElement>("button", { name: `Use for ${reference}` });

/** What the app was asked to give to components. */
export const given = (fake: FakeBackend): Record<string, unknown>[] =>
  fake.calls.flatMap(({ command, args }) => (command === "simulation_give_model" ? [args] : []));

export const simulationOf = (fake: FakeBackend, part: string): ComponentSimulation | null | undefined =>
  fake.project.circuits[0]?.components.find(({ id }) => id === part)?.simulation;

export const modelInFile = (name: string, content: Partial<ModelInFile> = {}): ModelInFile => ({
  name,
  pins: ["A", "K"],
  needs: [],
  presets: {},
  is_used_by_others: false,
  notes: [],
  ...content,
});

/** The user picks a file with these. */
export function pickFile(fake: FakeBackend, models: ModelInFile[], rest: Partial<PickedModels["models"]> = {}): void {
  fake.models.picked = { path: "C:\\Models\\Diodes.lib", models: { models, refused: [], left_out: [], ...rest } };
}
