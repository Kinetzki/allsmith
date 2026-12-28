import { readFileSync } from "node:fs";
import { join } from "node:path";

import type { ShippedApp } from "./shippedApp";

/** Documents as the app itself writes them, by the tests of its other half. */
const SAMPLE = join(import.meta.dirname, "../../src/generated/samples/electronics.json");

/** Opens an empty project from the start screen, puts a circuit with its board into it and shows the board. */
export async function openBlinker(app: ShippedApp, project: string): Promise<{ board: string }> {
  await app.click(await app.find("section[aria-label='Recent projects'] li button", project));
  await app.find("[aria-label='Modes'] button", "Boards");
  return addBlinker(app);
}

/** The same for a project that is open. */
export async function addBlinker(app: ShippedApp): Promise<{ board: string; id: string }> {
  const { circuits, boards, symbols, footprints } = JSON.parse(readFileSync(SAMPLE, "utf8"));
  const commands = [
    ...symbols.map((symbol: object) => ({ type: "add_symbol", symbol })),
    ...footprints.map((footprint: object) => ({ type: "add_footprint", footprint })),
    ...circuits.map((circuit: object) => ({ type: "add_circuit", circuit })),
    ...boards.map((board: object) => ({ type: "add_board", board })),
  ];
  await app.call("change_apply", { commands, label: "Add the sample" });
  const { name, id } = boards[0] as { name: string; id: string };
  await showBoard(app, name);
  return { board: name, id };
}

export async function showBoard(app: ShippedApp, board: string): Promise<void> {
  await app.click(await app.find("[aria-label='Modes'] button", "Boards"));
  await app.find("[aria-label='Boards'] [aria-current='true']", board);
}
