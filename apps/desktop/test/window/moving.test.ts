import { mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { afterAll, beforeAll, expect, it } from "vitest";

import { type Clip, ShippedApp } from "./shippedApp";

/** Documents as the app itself writes them, by the tests of its other half. */
const SAMPLE = join(import.meta.dirname, "../../src/generated/samples/electronics.json");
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
  await app.click(await app.find("section[aria-label='Recent projects'] li button", "Blinker project"));
  await app.find("[aria-label='Modes'] button", "Boards");
  const { circuits, boards, symbols, footprints } = JSON.parse(readFileSync(SAMPLE, "utf8"));
  const commands = [
    ...symbols.map((symbol: object) => ({ type: "add_symbol", symbol })),
    ...footprints.map((footprint: object) => ({ type: "add_footprint", footprint })),
    ...circuits.map((circuit: object) => ({ type: "add_circuit", circuit })),
    ...boards.map((board: object) => ({ type: "add_board", board })),
  ];
  await app.call("change_apply", { commands, label: "Add the sample" });
  await app.click(await app.find("[aria-label='Modes'] button", "Boards"));
  await app.find("[aria-label='Boards'] [aria-current='true']", boards[0].name);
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
