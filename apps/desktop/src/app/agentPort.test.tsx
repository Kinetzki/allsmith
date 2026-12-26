import { fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { callsOf, dialog, start } from "../../test/support/app";
import { fill, holdBack, submit, tick } from "../../test/support/form";
import { settle } from "../../test/support/open";
import type { FakeBackend } from "../dev/fakeBackend";
import type { PortStatus } from "../shared/contract";

const ACCESS = "Let AI agents work on the open project";
const SWITCH = "Let programs connect at an address";
const OPEN = "Programs can connect now.";
const KEY = "0a".repeat(32);

const isOn = (label: string) => screen.getByLabelText<HTMLInputElement>(label).checked;
const shown = (label: string | RegExp) => screen.getByLabelText<HTMLTextAreaElement>(label).value;
const alerts = () => within(dialog()).queryAllByRole("alert").map(({ textContent }) => textContent);

/** The settings, with agents let in unless told otherwise. */
async function settings(isAllowed = true): Promise<FakeBackend> {
  const fake = await start();
  fake.settings.agent_access = isAllowed;
  await submit("Settings");
  return fake;
}

async function flip(label: string): Promise<void> {
  tick(label);
  await settle();
}

async function chooseNumber(text: string): Promise<void> {
  fill("Port", text);
  screen.getByLabelText("Port").focus();
  screen.getByLabelText("Port").blur();
  await settle();
}

function answerWith(fake: FakeBackend, port: Partial<PortStatus>): void {
  const closed = { enabled: true, number: 46464, error: null, connection: null };
  const status = { enabled: true, listening: true, error: null, setup_command: null, port: { ...closed, ...port } };
  fake.on("agent_status", () => status);
}

describe("T-PANEL-11 the address for agents", () => {
  it("T-PANEL-11 is closed until it is switched on, and closes again", async () => {
    const fake = await settings();
    expect(isOn(SWITCH)).toBe(false);
    expect(shown("Port")).toBe("46464");
    expect(dialog().textContent).not.toContain(OPEN);
    await flip(SWITCH);
    expect(isOn(SWITCH)).toBe(true);
    expect(dialog().textContent).toContain(OPEN);
    await flip(SWITCH);
    expect(dialog().textContent).not.toContain(OPEN);
    expect(dialog().textContent).not.toContain(KEY);
    expect(callsOf(fake, "agent_set_port_enabled")).toEqual([
      ["agent_set_port_enabled", { enabled: true }],
      ["agent_set_port_enabled", { enabled: false }],
    ]);
  });

  it("T-PANEL-11 says that it stays closed while agents are not let in", async () => {
    await settings(false);
    await flip(SWITCH);
    const reason = "The address stays closed until you let AI agents work on the open project.";
    expect(dialog().textContent).toContain(reason);
    expect(dialog().textContent).not.toContain(OPEN);
    await flip(ACCESS);
    expect(dialog().textContent).not.toContain(reason);
    expect(dialog().textContent).toContain(OPEN);
  });

  it("T-PANEL-11 takes another number, and shows why one is refused beside it", async () => {
    const fake = await settings();
    await chooseNumber("8123");
    expect(callsOf(fake, "agent_set_port_number")).toEqual([["agent_set_port_number", { number: 8123 }]]);
    await flip(SWITCH);
    expect(shown(/\.mcp\.json/)).toContain("http://127.0.0.1:8123/mcp");
    await chooseNumber("80");
    expect(alerts()).toEqual(["The number of the port must be from 1024 to 65535."]);
    expect(shown("Port")).toBe("80");
    expect(shown(/\.mcp\.json/)).toContain("http://127.0.0.1:8123/mcp");
    await chooseNumber("8124");
    expect(alerts()).toEqual([]);
    expect(shown(/\.mcp\.json/)).toContain("http://127.0.0.1:8124/mcp");
  });

  it("T-PANEL-11 keeps a number that was typed right before the switch is used", async () => {
    const fake = await settings();
    const letNumberIn = holdBack(fake, "agent_set_port_number", ({ number }) => {
      fake.settings = { ...fake.settings, agent_port: { ...fake.settings.agent_port, number: number as number } };
    });
    fill("Port", "8123");
    screen.getByLabelText("Port").focus();
    tick(SWITCH);
    screen.getByLabelText("Port").blur();
    await letNumberIn();
    expect(isOn(SWITCH)).toBe(true);
    expect(shown(/\.mcp\.json/)).toContain("http://127.0.0.1:8123/mcp");
  });

  it("T-PANEL-11 hands out what each program has to be told", async () => {
    const writeText = vi.fn((_: string) => Promise.resolve());
    vi.stubGlobal("navigator", Object.assign(Object.create(navigator), { clipboard: { writeText } }));
    await settings();
    await flip(SWITCH);
    const header = { Authorization: `Bearer ${KEY}` };
    const server = { type: "http", url: "http://127.0.0.1:46464/mcp", headers: header };
    expect(JSON.parse(shown(/\.mcp\.json/))).toEqual({ mcpServers: { allsmith: server } });
    await submit("Copy");
    expect(writeText).toHaveBeenLastCalledWith(shown(/\.mcp\.json/));
    expect(screen.getByRole("button", { name: "Copied" })).toBeDefined();

    fill("Program", "Codex");
    await submit("Copy");
    expect(writeText).toHaveBeenLastCalledWith(shown(/config\.toml/));
    expect(shown(/config\.toml/)).toContain("[mcp_servers.allsmith]");

    fill("Program", "Another program");
    expect(shown(/^The address/)).toBe(server.url);
    expect(shown(/^The header Authorization/)).toBe(header.Authorization);
    const [address, authorization] = screen.getAllByRole("button", { name: "Copy" });
    address?.click();
    authorization?.click();
    await settle();
    expect(writeText.mock.calls.slice(-2)).toEqual([[server.url], [header.Authorization]]);
  });

  it("T-PANEL-11 shows the new key after it was replaced", async () => {
    const fake = await settings();
    await flip(SWITCH);
    expect(shown(/\.mcp\.json/)).toContain(KEY);
    await submit("Make a new key");
    expect(fake.count("agent_renew_key")).toBe(1);
    expect(shown(/\.mcp\.json/)).toContain("0b".repeat(32));
    expect(dialog().textContent).not.toContain(KEY);

    fake.refuse("agent_renew_key", { code: "SAVE_FAILED", message: "a new key could not be saved" });
    await submit("Make a new key");
    expect(alerts()).toEqual(["A new key could not be saved."]);
    expect(dialog().textContent).toContain(OPEN);
  });

  it("T-PANEL-11 says what is in the way, and tries again", async () => {
    const fake = await settings();
    answerWith(fake, { error: "Another program uses port 46464." });
    await flip(SWITCH);
    expect(alerts()).toEqual(["Programs cannot connect. Another program uses port 46464."]);
    expect(isOn(SWITCH)).toBe(true);
    fake.off("agent_status");
    // The window behind the settings has a button of this name, too.
    fireEvent.click(within(dialog()).getByRole("button", { name: "Try again" }));
    await settle();
    expect(fake.count("agent_set_port_enabled")).toBe(2);
    expect(alerts()).toEqual([]);
    expect(dialog().textContent).toContain(OPEN);
  });

  it("T-PANEL-11 shows it as closed when only saving that failed", async () => {
    const fake = await settings();
    await flip(SWITCH);
    fake.on("agent_set_port_enabled", () => {
      fake.settings.agent_port = { enabled: false, number: 46464 };
      throw { code: "SAVE_FAILED", message: "the port is closed now, but this could not be saved", details: null };
    });
    await flip(SWITCH);
    expect(alerts()).toEqual(["The port is closed now, but this could not be saved."]);
    expect(isOn(SWITCH)).toBe(false);
    expect(dialog().textContent).not.toContain(OPEN);
  });
});
