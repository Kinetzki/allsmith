import { act, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { callsOf, dialog, RENAME, start, text } from "../../test/support/app";
import { press, submit, tick } from "../../test/support/form";
import { settle } from "../../test/support/open";

const PORT = { enabled: false, number: 46464, error: null, connection: null };

const tree = () => within(screen.getByRole("navigation", { name: "Project" }));

describe("T-SHELL-03 agent access in the window", () => {
  it("T-SHELL-03 is off until switched on, and visible as long as it is on", async () => {
    const fake = await start();
    expect(screen.queryByRole("button", { name: "Agent access is on" })).toBeNull();
    press("Settings");
    await settle();
    const command = 'claude mcp add allsmith -- "C:\\allsmith\\cad-mcp.exe" --project "C:\\Projects\\Bracket"';
    expect(screen.getByDisplayValue(command)).toBeDefined();
    expect(screen.getByLabelText<HTMLInputElement>("Let AI agents work on the open project").checked).toBe(false);
    tick("Let AI agents work on the open project");
    await settle();
    expect(screen.getByText("Agents can connect to this project now.")).toBeDefined();
    press("Done");
    press("Agent access is on");
    await settle();
    tick("Let AI agents work on the open project");
    await settle();
    expect(callsOf(fake, "agent_set_enabled")).toEqual([
      ["agent_set_enabled", { enabled: true }],
      ["agent_set_enabled", { enabled: false }],
    ]);
    expect(screen.queryByText("Agent access is on")).toBeNull();
  });

  it("T-SHELL-03 shows agents as locked out when only saving the setting failed", async () => {
    const fake = await start();
    fake.settings.agent_access = true;
    press("Settings");
    await settle();
    fake.on("agent_set_enabled", () => {
      fake.settings.agent_access = false;
      throw { code: "SAVE_FAILED", message: "this could not be saved", details: null };
    });
    tick("Let AI agents work on the open project");
    await settle();
    expect(within(dialog()).getByRole("alert").textContent).toBe("This could not be saved.");
    expect(screen.getByLabelText<HTMLInputElement>("Let AI agents work on the open project").checked).toBe(false);
    expect(screen.queryByText("Agent access is on")).toBeNull();
  });

  it("T-SHELL-03 copies the command that connects Claude Code and says how to adapt it for Codex", async () => {
    await start();
    const writeText = vi.fn(() => Promise.resolve());
    vi.stubGlobal("navigator", Object.assign(Object.create(navigator), { clipboard: { writeText } }));
    press("Settings");
    await settle();
    await submit("Copy command");
    expect(writeText).toHaveBeenCalledWith('claude mcp add allsmith -- "C:\\allsmith\\cad-mcp.exe" --project "C:\\Projects\\Bracket"');
    expect(screen.getByRole("button", { name: "Copied" })).toBeDefined();
    expect(dialog().textContent).toContain("For Codex, start the line with codex instead of claude.");
  });

  it.each([
    ["the folder's name is not safe in a terminal", true, "Rename the folder without $, %, ! and quotation marks."],
    ["no project is open", false, "Open a project to see the command"],
  ])("T-SHELL-03 says why there is no command when %s", async (_, isOpen, reason) => {
    const fake = await start({ isOpen });
    fake.on("agent_status", () => ({ enabled: false, listening: false, error: null, setup_command: null, port: PORT }));
    press("Settings");
    await settle();
    expect(dialog().textContent).toContain(reason);
  });

  it("T-SHELL-03 says when agents are let in but cannot connect", async () => {
    const fake = await start();
    const error = "The connection for agents could not be opened.";
    fake.on("agent_status", () => ({ enabled: true, listening: false, error, setup_command: null, port: PORT }));
    press("Settings");
    await settle();
    expect(within(dialog()).getByRole("alert").textContent).toBe(`Agents cannot connect. ${error}`);
  });
});

describe("T-SHELL-02 agent changes in the window", () => {
  it("T-SHELL-02 names what an agent just did and offers to undo it", async () => {
    const fake = await start();
    await act(async () => void fake.change("agent", [RENAME], "Rename the bracket"));
    await settle();
    expect(text("status")).toContain("An agent changed the project: Rename the bracket");
    expect(tree().getByRole("button", { name: "New name" })).toBeDefined();
    await submit("Undo");
    expect(fake.count("change_undo")).toBe(1);
    expect(tree().queryByRole("button", { name: "New name" })).toBeNull();
    expect(text("status")).not.toContain("An agent changed the project");
  });

  it("T-SHELL-02 offers no undo when that would take back a step of the user", async () => {
    const fake = await start({ isDirty: true });
    await act(() => fake.emit({ type: "changed", revision: 2, actor: "agent", label: "Undo: Drill holes", changed: [] }));
    await settle();
    expect(text("status")).toContain("An agent changed the project: Undo: Drill holes");
    expect(screen.queryByRole("button", { name: "Undo" })).toBeNull();
  });

  it("T-SHELL-02 shows a running script, stops it on request and forgets it when it ends", async () => {
    const fake = await start();
    await act(() => fake.emit({ type: "transaction_started", actor: "agent", label: "Drill 40 holes" }));
    expect(text("status")).toContain("An agent is running Drill 40 holes.");
    await submit("Stop it");
    expect(fake.count("change_cancel_transaction")).toBe(1);
    await act(() => fake.emit({ type: "transaction_ended" }));
    expect(text("status")).not.toContain("An agent is running");
  });

  it("T-SHELL-02 drops the note once the user changes something", async () => {
    const fake = await start();
    await act(async () => void fake.change("agent", [RENAME], "Rename the bracket"));
    await act(async () => void fake.change("user", [{ type: "set_units", units: "inches" }], "Change units"));
    await settle();
    expect(text("status")).not.toContain("An agent changed the project");
    expect(screen.getByText("Units: in")).toBeDefined();
  });
});
