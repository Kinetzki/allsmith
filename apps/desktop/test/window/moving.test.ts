import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { afterAll, beforeAll, expect, it } from "vitest";

import { openBlinker } from "./blinker";
import { type Clip, ShippedApp } from "./shippedApp";

const COMPONENT = "U1";
/** From the old place to the new one, in pixels. */
const WAY = 160;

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

it("T-E2E-15: the picture follows when a component is moved and when that is undone", async () => {
  await openBlinker(app, "Blinker project");
  const canvas = await app.find("main canvas");
  await app.click(await app.find("aside button", COMPONENT));

  const [x, y] = [canvas.x + canvas.width / 2, canvas.y + canvas.height / 2];
  const around = (left: number): Clip => ({ x: left - 120, y: y - 80, width: 240, height: 160 });
  const look = async () => {
    await app.point(canvas.x + 5, canvas.y + 5);
    return { old: await app.picture(around(x)), new: await app.picture(around(x + WAY)) };
  };
  type Seen = Awaited<ReturnType<typeof look>>;
  const settled = async (isExpected: (seen: Seen) => boolean) =>
    expect.poll(async () => isExpected(await look()), { timeout: 20_000, interval: 200 }).toBe(true);

  let before = await look();
  await settled((seen) => {
    const isFinished = seen.old === before.old && seen.new === before.new && seen.old !== seen.new;
    before = seen;
    return isFinished;
  });
  await app.point(x, y);
  await app.press("m");
  await app.click({ x: x + WAY, y, width: 0, height: 0 });
  await settled((seen) => seen.old !== before.old && seen.new !== before.new);
  await app.press("z", true);
  await settled((seen) => seen.old === before.old && seen.new === before.new);
  expect(app.complaints).toEqual([]);
});
