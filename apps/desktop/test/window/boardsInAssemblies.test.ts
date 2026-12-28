import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { afterAll, beforeAll, expect, it } from "vitest";

import { openBlinker, showBoard } from "./blinker";
import { type Clip, ShippedApp } from "./shippedApp";
import { SOON } from "./stranger";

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

/** How much of a part of the window is green, from 0 to 1. */
const greenIn = async (clip: Clip) =>
  app.ask<number>(`(async () => {
    const bytes = Uint8Array.from(atob(${JSON.stringify(await app.picture(clip))}), (letter) => letter.charCodeAt(0));
    const image = await createImageBitmap(new Blob([bytes], { type: "image/png" }));
    const context = new OffscreenCanvas(image.width, image.height).getContext("2d");
    context.drawImage(image, 0, 0);
    const { data } = context.getImageData(0, 0, image.width, image.height);
    let green = 0;
    for (let at = 0; at < data.length; at += 4) {
      if (data[at + 1] > data[at] + 20 && data[at + 1] > data[at + 2] + 20) green += 1;
    }
    return green / (image.width * image.height);
  })()`);

it("T-E2E-50: a board goes from the Boards tab into a new assembly, which is one undo step", async () => {
  const { board } = await openBlinker(app, "Blinker project");

  await app.click(await app.find("[role=toolbar][aria-label='Board'] button", "Put into an assembly"));
  await app.click(await app.find("dialog button", "Insert"));
  await app.find("[aria-label='Assemblies'] [aria-current='true']", "Assembly 1");
  await app.find("section[aria-label='Parts and boards in this assembly'] li button", board);
  const view = await app.find("main canvas");
  await expect.poll(() => greenIn(view), SOON).toBeGreaterThan(0.05);

  await app.press("z", true);
  await app.find("[aria-label='Modes'] [aria-current='page']", "Circuits");
  await app.click(await app.find("[aria-label='Modes'] button", "Assemblies"));
  await app.find("[aria-label='Modes'] [aria-current='page']", "Assemblies");
  expect(await app.ask<number>("document.querySelectorAll(\"section[aria-label='Assemblies'] li\").length")).toBe(0);
  await showBoard(app, board);
  expect(app.complaints).toEqual([]);
});
