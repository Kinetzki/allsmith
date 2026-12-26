import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { afterAll, beforeAll, expect, it } from "vitest";

import { ShippedApp } from "./shippedApp";
import { call, openToPrograms, SOON } from "./stranger";

const NAME = "From outside";

let folder: string;
let app: ShippedApp;

beforeAll(async () => {
  folder = mkdtempSync(join(tmpdir(), "allsmith-window-"));
  const project = join(folder, "Bracket project");
  mkdirSync(project);
  app = await ShippedApp.start(join(folder, "home"), project);
});

afterAll(async () => {
  await app?.close();
  rmSync(folder, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
});

it("T-E2E-16: a program that only knows HTTP adds a part, and undo in the window takes it back", async () => {
  const allsmith = await openToPrograms(app, "Bracket project");

  const stranger = { ...allsmith.headers, Authorization: `Bearer ${"0".repeat(64)}` };
  expect((await fetch(allsmith.url, { method: "POST", headers: stranger, body: "{}" })).status).toBe(401);
  const { revision } = await call(allsmith, "project_info");
  await call(allsmith, "add_part", { base_revision: revision, name: NAME });
  await app.find("nav[aria-label='Project'] button", NAME);
  await app.press("z", true);
  const list = `document.querySelector("nav[aria-label='Project']").textContent`;
  await expect.poll(() => app.ask<string>(list), SOON).not.toContain(NAME);
  expect(app.complaints).toEqual([]);
});
