import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { type AddressInfo, createServer } from "node:net";
import { once } from "node:events";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { afterAll, beforeAll, expect, it } from "vitest";

import { ShippedApp } from "./shippedApp";

const NAME = "From outside";
const SOON = { timeout: 20_000, interval: 200 };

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

/** The usual one can be taken, by the app that the user works with. */
async function freePort(): Promise<number> {
  const server = createServer().listen(0, "127.0.0.1");
  await once(server, "listening");
  const { port } = server.address() as AddressInfo;
  server.close();
  await once(server, "close");
  return port;
}

/** What the settings show under this label, as soon as they do. */
const shown = (label: string) =>
  app.ask<string>(
    `[...document.querySelectorAll("dialog label")].find((one) => one.textContent.includes(${JSON.stringify(label)}))?.control.value ?? ""`,
  );

type Server = { url: string; headers: Record<string, string> };

/** A program that knows nothing but the address and the header. */
async function call(server: Server, tool: string, args: object): Promise<Record<string, unknown>> {
  const answer = await fetch(server.url, {
    method: "POST",
    headers: { ...server.headers, "Content-Type": "application/json", Accept: "application/json, text/event-stream" },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name: tool, arguments: args } }),
  });
  expect(answer.status).toBe(200);
  const { result } = (await answer.json()) as { result: { content: { text: string }[] } };
  return JSON.parse(result.content[0]?.text ?? "");
}

it("T-E2E-16: a program that only knows HTTP adds a part, and undo in the window takes it back", async () => {
  await app.click(await app.find("section[aria-label='Recent projects'] li button", "Bracket project"));
  await app.find("nav[aria-label='Project']");
  await app.click(await app.find("button[aria-label='Settings']"));
  const number = await freePort();
  await app.click(await app.find("dialog label", "Port"));
  await app.type(String(number));
  await app.click(await app.find("dialog label", "Let AI agents work on the open project"));
  await app.click(await app.find("dialog label", "Let programs connect at an address"));
  await expect.poll(() => shown(".mcp.json"), SOON).toContain(`"http://127.0.0.1:${number}/mcp"`);
  const { allsmith } = JSON.parse(await shown(".mcp.json")).mcpServers as { allsmith: Server };
  await app.click(await app.find("dialog button", "Done"));

  const stranger = { ...allsmith.headers, Authorization: `Bearer ${"0".repeat(64)}` };
  expect((await fetch(allsmith.url, { method: "POST", headers: stranger, body: "{}" })).status).toBe(401);
  const { revision } = await call(allsmith, "project_info", {});
  await call(allsmith, "add_part", { base_revision: revision, name: NAME });
  await app.find("nav[aria-label='Project'] button", NAME);
  await app.press("z", true);
  const list = `document.querySelector("nav[aria-label='Project']").textContent`;
  await expect.poll(() => app.ask<string>(list), SOON).not.toContain(NAME);
  expect(app.complaints).toEqual([]);
});
