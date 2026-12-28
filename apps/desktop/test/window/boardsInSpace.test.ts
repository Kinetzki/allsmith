import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { afterEach, beforeEach, expect, it } from "vitest";

import { addBlinker, openBlinker } from "./blinker";
import { greenIn } from "./pictures";
import { type Clip, ShippedApp } from "./shippedApp";
import { call, openToPrograms, SOON } from "./stranger";

const PROJECT = "Blinker project";
const SWITCH = "[role=group][aria-label='Show the board in'] button";
/** In milliseconds. The longest that anyone may have to wait for a board in 3D (Q31). */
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
