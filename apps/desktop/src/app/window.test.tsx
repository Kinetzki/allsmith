import { act, fireEvent, screen } from "@testing-library/react";
import { describe, expect, it, onTestFinished, vi } from "vitest";

import { callsOf, choose, shortcut, start, text } from "../../test/support/app";
import { doubleClick, fill, press, submit, turnTo } from "../../test/support/form";
import { settle } from "../../test/support/open";
import { IDS } from "../dev/sample";
import { openDocument, startTask, workspace } from "../shared/state/workspace";
import { shell } from "./shell";

describe("opening projects", () => {
  const STALE = "C:\\Projects\\Bracket";

  it("shows why a recent project is gone, creates nothing and lets the entry go", async () => {
    const fake = await start({ isOpen: false });
    fake.refuse("project_open_recent", { code: "NOT_FOUND", message: "The project folder no longer exists." });
    fireEvent.click(screen.getByText(STALE));
    await settle();
    expect(screen.getByRole("alert").textContent).toBe("The project folder no longer exists.");
    expect(callsOf(fake, "project_create", "project_open_folder")).toEqual([]);
    await submit("Remove Bracket from the list");
    expect(screen.queryByText(STALE)).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("T-PANEL-23 lets one recent project go at a double click, although the next one has moved up by then", async () => {
    const fake = await start({ isOpen: false });
    fake.settings = { ...fake.settings, recent: [STALE, "C:\\Projects\\Lamp"] };
    act(() => shell.set({ settings: fake.settings }));
    await doubleClick(() => screen.getAllByRole("button", { name: / from the list$/ })[0]);
    expect(fake.settings.recent).toEqual(["C:\\Projects\\Lamp"]);
  });

  it("creates a folder only for a new project", async () => {
    const fake = await start({ isOpen: false });
    await submit("New project…");
    expect(callsOf(fake, "project_create")).toEqual([["project_create", { discard: false }]]);
    expect(screen.getByRole("navigation", { name: "Project" })).toBeDefined();
  });

  it("stays on the start screen when the system dialog is cancelled", async () => {
    const fake = await start({ isOpen: false });
    fake.on("project_open_folder", () => null);
    await submit("Open project…");
    expect(screen.getByRole("heading", { name: "allsmith" })).toBeDefined();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("T-SHELL-05 warns when a power loss can damage the project that was opened", async () => {
    const fake = await start({ isOpen: false });
    fake.on("project_open_folder", () => (fake.info = { folder: "F:\\Lamp", recovery: "none", is_drive_fragile: true }));
    await shortcut("o");
    expect(text("alert")).toContain("This project is on a drive with FAT32 or exFAT.");
    fireEvent.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(text("alert")).not.toContain("FAT32");
  });

  it("keeps the open project when another one cannot be opened", async () => {
    const fake = await start();
    fake.refuse("project_open_folder", { code: "PROJECT_LOCKED", message: "This project is already open in another program." });
    await shortcut("o");
    expect(text("alert")).toContain("This project is already open in another program.");
    expect(screen.getByRole("button", { name: "Plate" })).toBeDefined();
  });

  it("says that a project is opening and does nothing at a second try", async () => {
    const fake = await start({ isOpen: false });
    let finish = () => {};
    fake.on("project_open_recent", ({ folder }) => {
      const info = { folder: String(folder), recovery: "none", is_drive_fragile: false } as const;
      return new Promise((resolve) => (finish = () => resolve((fake.info = info))));
    });
    expect(text("status")).toBe("");
    fireEvent.click(screen.getByText(STALE));
    await settle();
    expect(text("status")).toBe("Opening the project…");
    fireEvent.click(screen.getByText(STALE));
    await submit("New project…");
    await shortcut("o");
    expect(callsOf(fake, "project_create", "project_open_folder", "project_open_recent")).toHaveLength(1);
    finish();
    await settle();
    expect(screen.getByRole("navigation", { name: "Project" })).toBeDefined();
    await shortcut("o");
    expect(fake.count("project_open_folder")).toBe(1);
  });

  it("shows that it is working while another project replaces this one", async () => {
    const fake = await start();
    let cancel = () => {};
    fake.on("project_open_folder", () => new Promise((resolve) => (cancel = () => resolve(null))));
    await shortcut("o");
    expect(text("status")).toContain("Working…");
    cancel();
    await settle();
    expect(text("status")).toContain("Saved");
  });

  it.each([
    ["Close project", "project_close"],
    ["Exit", "window_close"],
    ["Open project…", "project_open_folder"],
  ])("shows what is really open when %s fails halfway", async (entry, command) => {
    const fake = await start();
    fake.on(command, () => {
      fake.info = null;
      throw { code: "INTERNAL", message: "The project was closed, but not cleanly.", details: null };
    });
    await choose(entry);
    expect(text("alert")).toContain("The project was closed, but not cleanly.");
    expect(screen.getByRole("heading", { name: "allsmith" })).toBeDefined();
  });
});

describe("the window", () => {
  it("goes on without a bar that breaks", async () => {
    await start();
    act(() => shell.set({ notice: { tone: "info", text: {} as string } }));
    expect(text("alert")).toContain("The message bar stopped working");
    expect(screen.getByRole("button", { name: "Plate" })).toBeDefined();
    expect(text("status")).toContain("Saved");
  });

  it("T-VIEW-03 keeps the panels working when there is no 3D view", async () => {
    const fake = await start();
    expect(text("alert")).toContain("The 3D view is not available");
    fireEvent.doubleClick(screen.getByRole("button", { name: "Plate" }));
    fill("Distance", "12");
    await submit("Apply");
    expect(fake.applied[0]?.commands[0]).toMatchObject({ type: "edit_feature", feature: IDS.plate });
    expect(text("status")).toContain("Unsaved changes");
  });

  it("keeps the browser's own menu for text fields", async () => {
    await start();
    act(() => workspace.set({ task: { type: "edit_feature", feature: IDS.plate } }));
    vi.stubEnv("DEV", false);
    onTestFinished(() => void vi.unstubAllEnvs());
    expect(fireEvent.contextMenu(screen.getByRole("button", { name: "Plate" }))).toBe(false);
    expect(fireEvent.contextMenu(screen.getByLabelText("Distance"))).toBe(true);
  });

  it("undoes and redoes with the keyboard, but leaves typing alone", async () => {
    const fake = await start({ isDirty: true });
    act(() => workspace.set({ task: { type: "edit_feature", feature: IDS.plate } }));
    await shortcut("z", screen.getByLabelText("Distance"));
    expect(fake.count("change_undo")).toBe(0);
    await shortcut("z");
    await shortcut("y");
    expect([fake.count("change_undo"), fake.count("change_redo")]).toEqual([1, 1]);
  });

  it("opens an imported part, and says where an export went", async () => {
    const fake = await start();
    fake.on("exchange_import_step", () => fake.change("user", [{ type: "add_part", id: IDS.joint, name: "Motor" }]));
    press("File");
    fireEvent.click(screen.getByText("Import STEP as a new part…"));
    await settle();
    expect(callsOf(fake, "exchange_import_step")).toEqual([["exchange_import_step", { part: null }]]);
    expect(workspace.get().document).toEqual({ type: "part", id: IDS.joint });
    press("File");
    fireEvent.click(screen.getByText("Export STL…"));
    await settle();
    const target = { type: "model", id: { type: "part", id: IDS.joint } };
    expect(callsOf(fake, "exchange_export")).toEqual([
      ["exchange_export", { target, format: "stl", despiteProblems: false }],
    ]);
    expect(text("status")).toContain("Exported to C:\\Projects\\Bracket\\bracket.step");
  });

  it.each([
    ["another document", () => openDocument({ type: "assembly", id: IDS.assembly })],
    ["a form", () => startTask({ type: "add_feature", kind: "extrude" })],
  ])("leaves the user in %s when an import finishes late", async (_, goOn) => {
    const fake = await start();
    let finish = () => {};
    fake.on("exchange_import_step", () => {
      const add = () => fake.change("user", [{ type: "add_part", id: IDS.joint, name: "Motor" }]);
      return new Promise((resolve) => (finish = () => resolve(add())));
    });
    await choose("Import STEP as a new part…");
    act(goOn);
    const chosen = workspace.get();
    finish();
    await settle();
    expect(workspace.get()).toEqual(chosen);
    await turnTo("Parts");
    expect(screen.getByRole("button", { name: "Motor" })).toBeDefined();
  });

  it("follows the chosen appearance and unit", async () => {
    const fake = await start();
    press("Settings");
    await settle();
    fill("Appearance", "Dark");
    await settle();
    expect(document.documentElement.dataset.theme).toBe("dark");
    fill("Units", "Inches");
    await settle();
    expect(fake.applied[0]?.commands).toEqual([{ type: "set_units", units: "inches" }]);
    expect(screen.getByText("Units: in")).toBeDefined();
  });

  it("removes the project's contents from the window when it is closed", async () => {
    const fake = await start();
    press("File");
    fireEvent.click(screen.getByText("Close project"));
    await settle();
    expect(fake.info).toBeNull();
    expect(screen.queryByRole("button", { name: "Plate" })).toBeNull();
    expect(screen.getByRole("heading", { name: "allsmith" })).toBeDefined();
  });
});
