import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { afterAll, beforeAll, expect, it } from "vitest";

import { openBlinker } from "./blinker";
import { greenIn } from "./pictures";
import { type Clip, ShippedApp } from "./shippedApp";
import { SOON } from "./stranger";

const SWITCH = "[role=group][aria-label='Show the board in'] button";
/** In milliseconds. The longest that anyone may have to wait for a board in 3D (Q31). */
const LONGEST_WAIT = 1000;

let folder: string;
let app: ShippedApp;

beforeAll(async () => {
  folder = mkdtempSync(join(tmpdir(), "allsmith-window-"));
  const project = join(folder, "Blinker project");
  mkdirSync(project);
  app = await ShippedApp.start(join(folder, "home"), project);
});

afterAll(async () => {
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

it("T-E2E-49: a board is seen in 3D within a second, and then flat as before", async () => {
  await openBlinker(app, "Blinker project");
  await app.call("project_save", {});
  const middle = middleOf(await app.find("main canvas"));
  let flat = "";
  const isDrawn = async () => {
    const before = flat;
    flat = await app.picture(middle);
    return flat === before;
  };
  await expect.poll(isDrawn, SOON).toBe(true);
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
