import { randomUUID } from "node:crypto";
import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { afterEach, beforeEach, expect, it } from "vitest";

import { type Clip, ShippedApp } from "./shippedApp";
import { call, openToPrograms, SOON } from "./stranger";

const NAME = "Box";
const SLIDER = "input[type=range]";

const PROJECT = "Box project";
const [ASSEMBLY, BASE, LID] = [randomUUID(), randomUUID(), randomUUID()];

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

/** A disc of 40 mm, `height` thick, that stands `above` the ground in the assembly. */
function disc(id: string, name: string, height: number, above: number): object[] {
  const [part, sketch, center] = [randomUUID(), randomUUID(), randomUUID()];
  const entities = [
    { id: center, construction: false, geometry: { type: "point", at: [0, 0] } },
    { id: randomUUID(), construction: false, geometry: { type: "circle", center, radius: 20 } },
  ];
  const outline = { type: "sketch", sketch: { plane: { type: "xy", offset: 0 }, entities, constraints: [] } };
  const body = { type: "extrude", sketch, distance: height, direction: "normal", operation: { type: "new_body" } };
  const placement = { translation: [0, 0, above], rotation: [0, 0, 0, 1] };
  return [
    { type: "add_part", id: part, name },
    { type: "add_feature", part, feature: { id: sketch, name: "", kind: outline }, after: null },
    { type: "add_feature", part, feature: { id: randomUUID(), name: "", kind: body }, after: null },
    { type: "add_instance", assembly: ASSEMBLY, instance: { id, name: "", part, grounded: above === 0, placement } },
  ];
}

/** Shows a base with a lid on it. Says where the picture is and how far below its upper edge the model begins. */
async function openBox() {
  const commands = [
    { type: "add_assembly", id: ASSEMBLY, name: NAME },
    ...disc(BASE, "Base", 10, 0),
    ...disc(LID, "Lid", 5, 10),
  ];
  await app.call("change_apply", { commands, label: "Add a box" });
  await app.call("project_save", {});
  await app.click(await app.find("[aria-label='Modes'] button", "Assemblies"));
  await app.find("[aria-label='Assemblies'] [aria-current='true']", NAME);
  const picture = await app.find("main canvas");
  const top = () => topOfModel(picture);
  await expect.poll(top, SOON).toBeLessThan(picture.height);
  return { top, before: await settled(top) };
}

const percent = () => app.ask<string>(`document.querySelector("${SLIDER}").value`).then(Number);

/** How far below the upper edge of the picture the model begins, in pixels. */
async function topOfModel({ x, y, width, height }: Clip): Promise<number> {
  const strip = (left: number, length: number) => app.picture({ x: left, y, width: 4, height: length });
  let [free, covered] = [0, height];
  while (covered - free > 1) {
    const middle = Math.round((free + covered) / 2);
    const isFree = (await strip(x + width / 2, middle)) === (await strip(x + width / 4, middle));
    [free, covered] = isFree ? [middle, covered] : [free, middle];
  }
  return covered;
}

/** What two looks after each other agree on. */
async function settled(look: () => Promise<number>): Promise<number> {
  let [last, seen] = [Number.NaN, Number.NaN];
  const agree = async () => {
    [last, seen] = [seen, await look()];
    return last === seen;
  };
  await expect.poll(agree, SOON).toBe(true);
  return seen;
}

it("T-E2E-29: a lid moves away from its base, comes nearer with the slider and is back in its place", async () => {
  await app.click(await app.find("section[aria-label='Recent projects'] li button", PROJECT));
  await app.find("[aria-label='Modes'] button", "Assemblies");
  const { top, before } = await openBox();

  await app.click(await app.find("button", "Exploded view"));
  const slider = await app.find(SLIDER);
  expect(await percent()).toBe(100);
  await expect.poll(top, SOON).not.toBe(before);
  const apart = await settled(top);
  const handle = { x: slider.x + slider.width - 5, y: slider.y + slider.height / 2 };
  await app.drag(handle, slider.x + slider.width * 0.4);
  const dragged = await percent();
  expect(Math.abs(dragged - 40)).toBeLessThan(5);
  await app.pressArrow("Left");
  expect(await percent()).toBe(dragged - 1);
  await app.pressArrow("Right");
  expect(await percent()).toBe(dragged);
  await expect.poll(top, SOON).toBeGreaterThan(apart);

  await app.click(await app.find("button", "Exploded view"));
  await expect.poll(top, SOON).toBe(before);
  expect(await app.ask(`document.querySelector("${SLIDER}")`)).toBeNull();
  const { snapshot } = await app.call<{ snapshot: { dirty: boolean } }>("query_snapshot", { known: null });
  expect(snapshot.dirty).toBe(false);
  expect(app.complaints).toEqual([]);
});

it("T-E2E-30: the picture follows a joint that an agent changes and the user takes back, and the parts stay apart", async () => {
  const server = await openToPrograms(app, PROJECT);
  const { top, before } = await openBox();
  await app.click(await app.find("button", "Exploded view"));
  await expect.poll(top, SOON).not.toBe(before);
  const origin = (instance: string) => ({ instance, at: { type: "origin" } });
  const joint = { id: randomUUID(), name: "Lift", parent: origin(BASE), child: origin(LID), flip: false };
  const lift = async (type: "add_joint" | "edit_joint", distance: number) => {
    const { revision } = await call(server, "project_info");
    const edits = [{ type, joint: { ...joint, motion: { type: "slider", distance } } }];
    await call(server, "edit_assembly", { base_revision: revision, assembly: ASSEMBLY, edits });
    // The notice about it covers a part of the picture. Its button to undo comes last and moves the other one.
    await app.find("[role='status'] button", "Undo");
    await app.click(await app.find("[role='status'] button[aria-label='Dismiss']"));
  };
  await lift("add_joint", 10);
  const low = await settled(top);
  await lift("edit_joint", 25);
  await expect.poll(top, SOON).not.toBe(low);
  expect(await percent()).toBe(100);

  await app.press("z", true);
  await expect.poll(top, SOON).toBe(low);
  expect(await percent()).toBe(100);
  expect(app.complaints).toEqual([]);
});
