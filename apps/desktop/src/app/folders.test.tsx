import { screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { answer, callsOf, dialog, start } from "../../test/support/app";
import { submit } from "../../test/support/form";
import { settle } from "../../test/support/open";
import type { FakeBackend } from "../dev/fakeBackend";

const USUAL = "C:\\Users\\Sample\\Documents\\allsmith\\library";
const NETWORK = "D:\\Electronics\\Parts";

const group = (name: string) => within(within(dialog()).getByRole("group", { name }));
const buttons = (name: string) => group(name).queryAllByRole("button").map(({ textContent }) => textContent);

/** The folder that is shown for something, which is its first line. */
const folderOf = (name: string) => within(dialog()).getByRole("group", { name }).querySelector("p")?.textContent;

async function pressIn(name: string, button: string): Promise<void> {
  group(name).getByRole("button", { name: button }).click();
  await settle();
}

async function openSettings(prepare?: (fake: FakeBackend) => void): Promise<FakeBackend> {
  const fake = await start();
  prepare?.(fake);
  await submit("Settings");
  return fake;
}

const changes = (fake: FakeBackend) => callsOf(fake, "settings_choose_folder", "settings_usual_folder");

describe("T-PANEL-10 the folders outside the project", () => {
  it("T-PANEL-10 are the usual ones at first", async () => {
    await openSettings();
    expect(folderOf("Own library")).toBe(USUAL);
    expect(dialog().textContent).toContain("It is made when you add the first part.");
    expect(folderOf("3D shapes of KiCad")).toBe("Where KiCad is installed");
    expect(buttons("Own library")).toEqual(["Choose…"]);
    expect(buttons("3D shapes of KiCad")).toEqual(["Choose…"]);
  });

  it.each([
    ["Own library", "library", USUAL, { library: NETWORK, shapes: null }],
    ["3D shapes of KiCad", "shapes", "Where KiCad is installed", { library: null, shapes: NETWORK }],
  ])("T-PANEL-10 %s can be somewhere else, and in the usual place again", async (name, kind, usual, folders) => {
    const fake = await openSettings();
    fake.folder = NETWORK;
    await pressIn(name, "Choose…");
    expect(fake.settings.folders).toEqual(folders);
    expect(folderOf(name)).toBe(NETWORK);
    await pressIn(name, "Use the usual folder");
    expect(folderOf(name)).toBe(usual);
    expect(buttons(name)).toEqual(["Choose…"]);
    expect(document.activeElement?.textContent).toBe("Choose…");
    expect(changes(fake)).toEqual([
      ["settings_choose_folder", { kind }],
      ["settings_usual_folder", { kind }],
    ]);
    await answer("Done");
    await submit("Settings");
    expect(folderOf(name)).toBe(usual);
  });

  it("T-PANEL-10 stay as they are when the choice is cancelled", async () => {
    const fake = await openSettings();
    await pressIn("Own library", "Choose…");
    expect(changes(fake)).toEqual([["settings_choose_folder", { kind: "library" }]]);
    expect(folderOf("Own library")).toBe(USUAL);
    expect(within(dialog()).queryByRole("alert")).toBeNull();
  });

  it("T-PANEL-10 one that is refused is named with the reason, where it was chosen", async () => {
    const fake = await openSettings();
    fake.refuse("settings_choose_folder", { code: "SAVE_FAILED", message: "E:\\Parts cannot be used: the settings could not be saved" });
    await pressIn("3D shapes of KiCad", "Choose…");
    expect(group("3D shapes of KiCad").getByRole("alert").textContent).toBe(
      "E:\\Parts cannot be used: the settings could not be saved.",
    );
    expect(folderOf("3D shapes of KiCad")).toBe("Where KiCad is installed");
    expect(group("Own library").queryByRole("alert")).toBeNull();
    fake.off("settings_choose_folder");
    fake.folder = NETWORK;
    await pressIn("3D shapes of KiCad", "Choose…");
    expect(group("3D shapes of KiCad").queryByRole("alert")).toBeNull();
    expect(folderOf("3D shapes of KiCad")).toBe(NETWORK);
  });

  it("T-PANEL-10 the library tells which of its files cannot be read", async () => {
    await openSettings((fake) => {
      fake.library.skipped = [{ file: "Old.lib", reason: "It is from KiCad 5. Open and save it in KiCad 10 first." }];
    });
    expect(buttons("Own library")).toEqual(["1 file of your library cannot be read", "Choose…"]);
    await pressIn("Own library", "1 file of your library cannot be read");
    const table = screen.getByRole("table", { name: "Files that cannot be read" });
    expect(within(table).getAllByRole("cell").map(({ textContent }) => textContent)).toEqual([
      "Old.lib",
      "It is from KiCad 5. Open and save it in KiCad 10 first.",
    ]);
  });

  it("T-PANEL-10 a computer without a folder for documents needs a choice", async () => {
    await openSettings((fake) => fake.on("library_own", () => ({ folder: null, exists: false, skipped: [] })));
    expect(folderOf("Own library")).toBe("There is no folder for documents. Choose another one.");
  });
});

describe("T-PANEL-22 the folder for projects of agents", () => {
  const PLACE = "Projects of agents";
  const NONE = "No folder, so agents cannot create projects";

  it("T-PANEL-22 is nowhere until the user chooses one, and can be given up again", async () => {
    const fake = await openSettings();
    expect([folderOf(PLACE), buttons(PLACE)]).toEqual([NONE, ["Choose…"]]);
    fake.folder = "D:\\Agents";
    await pressIn(PLACE, "Choose…");
    expect(fake.settings).toMatchObject({ agent_projects: "D:\\Agents", folders: { library: null, shapes: null } });
    expect([folderOf(PLACE), buttons(PLACE)]).toEqual(["D:\\Agents", ["Choose…", "Use no folder"]]);
    await pressIn(PLACE, "Use no folder");
    expect([folderOf(PLACE), buttons(PLACE)]).toEqual([NONE, ["Choose…"]]);
    expect(changes(fake)).toEqual([
      ["settings_choose_folder", { kind: "agent_projects" }],
      ["settings_usual_folder", { kind: "agent_projects" }],
    ]);
  });

  it("T-PANEL-22 stays as it is when another one is refused", async () => {
    const fake = await openSettings();
    fake.refuse("settings_choose_folder", { code: "SAVE_FAILED", message: "D:\\Agents cannot be used" });
    await pressIn(PLACE, "Choose…");
    expect(group(PLACE).getByRole("alert").textContent).toBe("D:\\Agents cannot be used.");
    expect(folderOf(PLACE)).toBe(NONE);
  });
});
