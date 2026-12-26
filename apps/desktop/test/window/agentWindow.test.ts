import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { afterAll, beforeAll, expect, it } from "vitest";

import { ShippedApp } from "./shippedApp";
import { call, openToPrograms, send, type Server, SOON } from "./stranger";

let folder: string;
let app: ShippedApp;
let server: Server;

beforeAll(async () => {
  folder = mkdtempSync(join(tmpdir(), "allsmith-window-"));
  const project = join(folder, "Lamp project");
  mkdirSync(project);
  app = await ShippedApp.start(join(folder, "home"), project);
});

afterAll(async () => {
  await app?.close();
  rmSync(folder, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
});

/** A change on top of whatever the project is now. */
async function change(tool: string, args: object): Promise<Record<string, unknown>> {
  const { revision } = await call(server, "project_info");
  return call(server, tool, { base_revision: revision, ...args });
}

/** A board with a resistor on it. */
async function makeBoard(): Promise<string> {
  const resistor = { symbol: "Device:R", reference: "R1", footprint: "Resistor_SMD:R_0603_1608Metric" };
  const { circuit } = await change("add_circuit", { name: "Lamp" });
  await change("edit_circuit", { circuit, edits: [{ type: "add_components", components: [resistor] }] });
  const outline = [{ type: "rectangle", from: [0, 0], to: [30, 20] }];
  const { board } = await change("add_board", { name: "Lamp", circuit, outline });
  await change("edit_board", { board, edits: [{ type: "place", component: "R1", at: [10, 10] }] });
  return board as string;
}

interface Seen {
  window: {
    panes: { document: object | null }[];
    selected: { items: { first: { reference: string }[] } };
    settings_open: boolean;
  };
}

/** From the head of a PNG. */
const sizeOf = (png: string) => [16, 20].map((at) => Buffer.from(png, "base64").readUInt32BE(at));

it("T-E2E-28: an agent shows a component in the window, asks what is selected and takes a picture", async () => {
  server = await openToPrograms(app, "Lamp project");
  const id = await makeBoard();
  const document = { type: "board", id };
  expect(await call(server, "show_in_app", { document: { ...document, items: ["R1"] } })).toEqual({ shown: true });
  await app.find("[role=application][aria-label='Board Lamp']");
  const { window } = await call<Seen>(server, "app_info");
  expect(window.panes.map((pane) => pane.document)).toEqual([document]);
  expect(window.selected.items.first.map(({ reference }) => reference)).toEqual(["R1"]);

  const [content] = (await send(server, "render_app", {})).content;
  if (content?.type !== "image") throw new Error("There is no picture.");
  const size = await app.ask<number[]>("[innerWidth, innerHeight].map((length) => Math.round(length * devicePixelRatio))");
  expect(sizeOf(content.data)).toEqual(size);

  await app.click(await app.find("button[aria-label='Settings']"));
  await app.find("dialog button", "Done");
  expect(await call(server, "render_app")).toMatchObject({ code: "NOT_ALLOWED" });
  expect(await call(server, "show_in_app", { document })).toMatchObject({ code: "USER_BUSY" });
  await app.click(await app.find("dialog button", "Done"));
  await expect.poll(async () => (await send(server, "render_app", {})).content[0]?.type, SOON).toBe("image");
  expect(app.complaints).toEqual([]);
});
