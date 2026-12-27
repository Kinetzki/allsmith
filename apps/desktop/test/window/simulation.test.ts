import { randomUUID } from "node:crypto";
import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { afterAll, beforeAll, expect, it } from "vitest";

import type { Circuit, CircuitStep, NewComponent, SavedSetup } from "../../src/shared/contract";
import { ShippedApp } from "./shippedApp";

const NAME = "Filter";
/** A wire along this line goes through the middle of the page. */
const MIDDLE = 105.41;
const [CIRCUIT, PAGE] = [randomUUID(), randomUUID()];

/** 5 V charge 1 µF over 1 kΩ, so after 1 ms there are 63.2 % of them. */
const CHARGING: SavedSetup = {
  id: randomUUID(),
  name: "Charging",
  setup: {
    zero: null,
    sources: [
      {
        name: "supply",
        plus: { net: "IN" },
        minus: null,
        gives: { voltage: { type: "constant", value: 5 } },
        inner_resistance: null,
      },
    ],
    loads: [],
    calculation: { type: "over_time", duration: 0.005, start: "from_zero", largest_step: null },
    currents: [],
    measurements: [
      {
        name: "After 1 ms",
        of: { voltage: { plus: { net: "OUT" }, minus: null } },
        value: { type: "at_time", time: 0.001 },
        during: null,
        at_least: null,
        at_most: null,
      },
    ],
    variation: null,
  },
  shown: [{ net: "IN" }],
};

const EMPTY: Circuit = {
  id: CIRCUIT,
  name: NAME,
  pages: [{ id: PAGE, name: "Page 1", size: [297, 210], wires: [], labels: [], supplies: [], texts: [] }],
  components: [],
  test_setups: [CHARGING],
  accepted: [],
};

const lying = (symbol: string, reference: string, value: string, x: number): NewComponent => ({
  symbol,
  reference,
  value,
  footprint: null,
  unit: 1,
  page: PAGE,
  at: [x, MIDDLE],
  turn: 90,
  mirrored: false,
});

const DRAWN: CircuitStep[] = [
  {
    type: "add_components",
    components: [lying("Device:R", "R1", "1k", 111.76), lying("Device:C", "C1", "1u", 185.42)],
  },
  { type: "add_wires", page: PAGE, wires: [[[115.57, MIDDLE], [181.61, MIDDLE]]] },
  {
    type: "add_labels",
    page: PAGE,
    labels: [
      { net: "IN", at: [107.95, MIDDLE], turn: 180 },
      { net: "OUT", at: [120.65, MIDDLE], turn: 90 },
      { net: "GND", at: [189.23, MIDDLE], turn: 0 },
    ],
  },
];

let folder: string;
let app: ShippedApp;

beforeAll(async () => {
  folder = mkdtempSync(join(tmpdir(), "allsmith-window-"));
  const project = join(folder, "Filter project");
  mkdirSync(project);
  app = await ShippedApp.start(join(folder, "home"), project);
});

afterAll(async () => {
  await app?.close();
  rmSync(folder, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
});

it("T-SEAM-66, T-SEAM-67: a saved test setup runs, and a click on a net in the schematic adds its curve", async () => {
  await app.click(await app.find("section[aria-label='Recent projects'] li button", "Filter project"));
  await app.find("[aria-label='Modes'] button", "Circuits");
  await app.call("change_apply", { commands: [{ type: "add_circuit", circuit: EMPTY }], label: "Add the circuit" });
  await app.call("change_draft", { circuit: CIRCUIT, steps: DRAWN, label: "Draw the filter" });
  await app.click(await app.find("[aria-label='Modes'] button", "Circuits"));
  await app.find("[aria-label='Circuits'] [aria-current='true']", NAME);

  const panel = "section[aria-label='Simulation']";
  await app.click(await app.find("[role=toolbar] button", "Simulate"));
  await app.click(await app.find(`${panel} button`, "Run"));
  await app.find(`${panel} section[aria-label='Measurements'] td`, "3.16");
  await app.find(`${panel} [role=application] path.sm-line`, "IN");
  const drawn = () => app.ask<string[]>(`[...document.querySelectorAll("path.sm-line")].map((one) => one.textContent)`);
  expect(await drawn()).toEqual(["IN"]);

  await app.click(await app.find("main button[aria-label='Fit the page in the window']"));
  const schematic = await app.find("main canvas");
  await app.click(schematic);
  await app.find(`${panel} button[aria-label='Take OUT away']`);
  await expect.poll(drawn, { timeout: 20_000, interval: 100 }).toEqual(["IN", "OUT"]);
  expect(app.complaints).toEqual([]);
});
