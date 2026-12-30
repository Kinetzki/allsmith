import { randomUUID } from "node:crypto";
import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as pause } from "node:timers/promises";

import { afterEach, beforeEach, expect, it } from "vitest";

import type { Project } from "../../src/shared/contract";
import { addBlinker, openBlinker } from "./blinker";
import { cylinder } from "./parts";
import { greenIn } from "./pictures";
import { type Clip, ShippedApp } from "./shippedApp";
import { call, openToPrograms, SOON } from "./stranger";

const PROJECT = "Blinker project";
const SWITCH = "[role=group][aria-label='Show the board in'] button";
/** In milliseconds. The longest that anyone may have to wait for a board in 3D (Q31), or for a shape on it (Q41). */
const LONGEST_WAIT = 1000;

let folder: string;
let app: ShippedApp;

beforeEach(async () => {
  folder = mkdtempSync(join(tmpdir(), "allsmith-window-"));
  const project = join(folder, PROJECT);
  mkdirSync(project);
  app = await ShippedApp.start(join(folder, "home"), project);
});

afterEach(async () => {
  await app?.close();
  rmSync(folder, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
});

/** The part of the view that the board fills, without what lies over the corners. */
const middleOf = ({ x, y, width, height }: Clip): Clip => ({
  x: Math.round(x + width * 0.15),
  y: Math.round(y + height * 0.2),
  width: Math.round(width * 0.7),
  height: Math.round(height * 0.6),
});

/** What the view shows as soon as that no longer changes. */
async function settledPicture(clip: Clip): Promise<string> {
  let picture = "";
  const isDrawn = async () => {
    const before = picture;
    picture = await app.picture(clip);
    return picture === before;
  };
  await expect.poll(isDrawn, SOON).toBe(true);
  return picture;
}

it("T-E2E-49: a board is seen in 3D within a second, and then flat as before", async () => {
  await openBlinker(app, PROJECT);
  await app.call("project_save", {});
  const middle = middleOf(await app.find("main canvas"));
  const flat = await settledPicture(middle);
  expect(await greenIn(app, middle)).toBeLessThan(0.01);

  const inSpace = await app.find(SWITCH, "3D");
  const start = performance.now();
  await app.click(inSpace);
  await expect.poll(() => greenIn(app, middle), { ...SOON, interval: 20 }).toBeGreaterThan(0.05);
  const waited = performance.now() - start;
  await app.click(await app.find(SWITCH, "2D"));
  await expect.poll(() => app.picture(middle), SOON).toBe(flat);

  console.log(`The board was seen in 3D after ${Math.round(waited)} ms.`);
  expect(waited).toBeLessThan(LONGEST_WAIT);
  const { snapshot } = await app.call<{ snapshot: { dirty: boolean } }>("query_snapshot", { known: null });
  expect(snapshot.dirty).toBe(false);
  expect(app.complaints).toEqual([]);
});

it("T-E2E-52: an agent shows a component of a board in 3D and hears that it is shown like that", async () => {
  const server = await openToPrograms(app, PROJECT);
  const { board, id } = await addBlinker(app);
  const middle = middleOf(await app.find("main canvas"));
  const document = { type: "board", id };
  const show = async (more: object) =>
    expect(await call(server, "show_in_app", { document: { ...document, ...more } })).toEqual({ shown: true });
  const seen = async () => (await call<{ window: object }>(server, "app_info")).window;

  await show({ view: "3d" });
  await expect.poll(() => greenIn(app, middle), SOON).toBeGreaterThan(0.05);
  const dark = await settledPicture(middle);
  await show({ view: "3d", items: ["U1"] });
  await expect.poll(() => app.picture(middle), SOON).not.toBe(dark);
  expect(await seen()).toMatchObject({
    panes: [{ document, view: "3d" }],
    selected: { items: { total: 1, first: [{ reference: "U1" }] } },
  });

  await show({});
  await app.find(`[role=application][aria-label='Board ${board}']`);
  expect(await seen()).toMatchObject({ panes: [{ document, view: "2d" }] });
  expect(app.complaints).toEqual([]);
});

it("T-E2E-55: a component without a 3D shape gets one from a STEP file, which is one undo step", async () => {
  const [FOOTPRINT, FILE] = ["PinHeader_2x03_P2.54mm_Vertical", "plug.step"];
  const server = await openToPrograms(app, PROJECT);
  const { id } = await addBlinker(app);
  const footprint = async () => {
    const { snapshot } = await app.call<{ snapshot: { project: Project } }>("query_snapshot", { known: null });
    const found = snapshot.project.footprints.find(({ name }) => name === FOOTPRINT);
    if (!found) throw new Error(`${FOOTPRINT} is missing`);
    return found;
  };
  const plug = randomUUID();
  const edits = [{ type: "remove_shape", index: 0 }];
  const commands = [...cylinder(plug, "Plug", 4, 12), { type: "edit_footprint", footprint: (await footprint()).id, edits }];
  await app.call("change_apply", { commands, label: "Take the shape away" });
  await call(server, "export_file", { item: { type: "part", id: plug }, format: "step", path: FILE });
  await call(server, "show_in_app", { document: { type: "board", id, view: "3d" } });
  const middle = middleOf(await app.find("main canvas"));
  await expect.poll(() => greenIn(app, middle), SOON).toBeGreaterThan(0.05);
  await app.find("main p", "no 3D shape.");
  const before = await settledPicture(middle);
  const withoutShape = () => app.ask<number>("Number.parseInt(document.querySelector('.bx-line p')?.textContent ?? '0', 10)");
  const amount = await withoutShape();

  const { revision } = await call(server, "project_info");
  await call(server, "add_shape", { base_revision: revision, footprint: FOOTPRINT, path: FILE });
  const start = performance.now();
  await expect.poll(withoutShape, { ...SOON, interval: 20 }).toBe(amount - 1);
  await expect.poll(() => app.picture(middle), { ...SOON, interval: 20 }).not.toBe(before);
  const waited = performance.now() - start;
  expect((await footprint()).models).toMatchObject([{ file: FILE, origin: { type: "file" } }]);

  await app.press("z", true);
  await expect.poll(withoutShape, SOON).toBe(amount);
  await expect.poll(() => app.picture(middle), SOON).toBe(before);
  expect((await footprint()).models).toEqual([]);

  await app.press("y", true);
  await expect.poll(withoutShape, SOON).toBe(amount - 1);
  await app.click(await app.find("aside button", "J1"));
  const button = "[role=group].sh-shapes button";
  const turn = await app.find(`${button}[aria-label='Turn about X by 90°']`);
  const upright = await settledPicture(middle);
  const [added] = (await footprint()).models;
  await app.click(turn);
  await expect.poll(() => app.picture(middle), SOON).not.toBe(upright);
  const [turned] = (await footprint()).models;
  expect(turned?.rotation).not.toEqual(added?.rotation);
  expect({ ...turned, offset: added?.offset, rotation: added?.rotation }).toEqual(added);
  for (const _ of ["the turn", "the shape"]) await app.press("z", true);
  await expect.poll(withoutShape, SOON).toBe(amount);

  // Nobody answers Windows' own dialog here. The button waits as long as it is open.
  await app.click(await app.find(button, "Choose a file…"));
  await app.find(`${button}:disabled`);
  await pause(1000);
  expect(await app.ask(`document.querySelector("${button}").disabled`)).toBe(true);

  console.log(`The shape was seen ${Math.round(waited)} ms after its file was read.`);
  expect(waited).toBeLessThan(LONGEST_WAIT);
  expect(app.complaints).toEqual([]);
});
