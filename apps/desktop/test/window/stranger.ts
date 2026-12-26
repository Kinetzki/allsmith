import { once } from "node:events";
import { type AddressInfo, createServer } from "node:net";

import { expect } from "vitest";

import type { ShippedApp } from "./shippedApp";

export const SOON = { timeout: 20_000, interval: 200 };

/** What the settings give to a program that wants to connect. */
export type Server = { url: string; headers: Record<string, string> };

type Reply = { isError?: boolean; content: ({ type: "text"; text: string } | { type: "image"; data: string })[] };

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
const shown = (app: ShippedApp, label: string) =>
  app.ask<string>(
    `[...document.querySelectorAll("dialog label")].find((one) => one.textContent.includes(${JSON.stringify(label)}))?.control.value ?? ""`,
  );

/**
 * Lets programs in as a user does, with the project of this name open. What the app answers adds lines to the settings
 * and moves the rest down, so each answer has to be there before the next click.
 */
export async function openToPrograms(app: ShippedApp, project: string): Promise<Server> {
  await app.click(await app.find("section[aria-label='Recent projects'] li button", project));
  await app.find("nav[aria-label='Project']");
  await app.click(await app.find("button[aria-label='Settings']"));
  await app.find("dialog fieldset:first-of-type .pn-folder:not(:empty)");
  const number = await freePort();
  await app.click(await app.find("dialog label", "Port"));
  await app.type(String(number));
  await app.click(await app.find("dialog label", "Let AI agents work on the open project"));
  await app.find("dialog p", "Agents can connect to this project now.");
  await app.click(await app.find("dialog label", "Let programs connect at an address"));
  await expect.poll(() => shown(app, ".mcp.json"), SOON).toContain(`"http://127.0.0.1:${number}/mcp"`);
  const { allsmith } = JSON.parse(await shown(app, ".mcp.json")).mcpServers as { allsmith: Server };
  await app.click(await app.find("dialog button", "Done"));
  return allsmith;
}

/** As a program does that knows nothing but the address and the header. */
export async function send(server: Server, tool: string, args: object): Promise<Reply> {
  const answer = await fetch(server.url, {
    method: "POST",
    headers: { ...server.headers, "Content-Type": "application/json", Accept: "application/json, text/event-stream" },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name: tool, arguments: args } }),
  });
  expect(answer.status).toBe(200);
  return ((await answer.json()) as { result: Reply }).result;
}

/** What a tool answers, or why it refuses. */
export async function call<T = Record<string, unknown>>(server: Server, tool: string, args: object = {}): Promise<T> {
  const [content] = (await send(server, tool, args)).content;
  if (content?.type !== "text") throw new Error(`${tool} gave no text`);
  return JSON.parse(content.text) as T;
}
