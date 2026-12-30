import { act, fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { answer, callsOf, choose, dialog, onlyElectronics, start, text } from "../../test/support/app";
import { holdBackChanges, turnTo } from "../../test/support/form";
import { lendSpaces } from "../../test/support/inSpace";
import { changeAs } from "../../test/support/open";
import { box, boxes, click, isTicked, lines } from "../../test/support/ticks";
import type { FakeBackend } from "../dev/fakeBackend";
import { id, IDS } from "../dev/sample";
import type { Command, ExportItem, Project } from "../shared/contract";
import { backend } from "../shared/ipc/backend";
import { shell } from "./shell";

const EXPORT = "Export parts as STL files…";
const NOSE = id(700);
const LID = id(701);
const FOLDER = "C:\\Projects\\Bracket";
const AGAIN = "Choose another folder…";

/** Four parts, and the last one is only begun. */
function fill(project: Project): void {
  const [bracket] = project.parts;
  project.parts.push({ ...structuredClone(bracket!), id: NOSE, name: "Nose" }, { id: LID, name: "Lid", features: [] });
}

async function openList(prepare = fill): Promise<FakeBackend> {
  lendSpaces();
  const fake = await start({ prepare });
  await choose(EXPORT);
  return fake;
}

const question = () => screen.queryByRole("dialog");
const title = () => within(dialog()).getByRole("heading", { level: 2 }).textContent;
const sum = () => within(dialog()).getByText(/^\d+ of \d+ parts|^No part/).textContent;
const goesOn = () => !within(dialog()).getByRole<HTMLButtonElement>("button", { name: "Export…" }).disabled;
const exported = (fake: FakeBackend) =>
  callsOf(fake, "exchange_export_all").map(([, args]) => (args as { items: ExportItem[] }).items.map((item) => item.id));

const choice = (parts: string[], chosen: boolean): Command => {
  return { type: "choose_for_export", items: parts.map((part): ExportItem => ({ type: "part", id: part })), chosen };
};
const leftOut = ({ project }: FakeBackend) => project.parts.filter((part) => part.left_out_of_export).map(({ name }) => name);

function isOffered(): boolean {
  fireEvent.click(screen.getByRole("button", { name: "File" }));
  const isEnabled = screen.getByText(EXPORT).closest("button")?.disabled === false;
  fireEvent.click(screen.getByRole("button", { name: "File" }));
  return isEnabled;
}

describe("T-PANEL-45 the list of the parts for STL files", () => {
  it("T-PANEL-45 has a tick for each part and one for all, and says how many files there will be", async () => {
    const fake = await openList();
    expect(title()).toBe("Which parts do you want as STL files?");
    expect(lines()).toEqual([
      ["All parts", true],
      ["Bracket plate", true],
      ["Pin block", true],
      ["Nose", true],
      ["Lid no body yet", false],
    ]);
    expect(sum()).toBe("3 of 4 parts, one file each.");
    expect(document.activeElement?.textContent).toBe("Export…");
    expect(exported(fake)).toEqual([]);
  });

  it("T-PANEL-45 is there whatever is open, as long as the project has a part", async () => {
    await start();
    await turnTo("Drawings");
    expect(isOffered()).toBe(true);
  });

  it("T-PANEL-45 is not there in a project without parts", async () => {
    await start({ prepare: onlyElectronics() });
    expect(isOffered()).toBe(false);
  });

  it("T-PANEL-45 counts along with every tick, also with the one for all", async () => {
    await openList();
    click("Nose");
    expect([isTicked(box("All parts")), sum()]).toEqual(["in part", "2 of 4 parts, one file each."]);
    click("All parts");
    expect([isTicked(box("Nose")), isTicked(box("All parts")), sum()]).toEqual([true, true, "3 of 4 parts, one file each."]);
    click("All parts");
    expect(lines().map(([, ticked]) => ticked)).toEqual([false, false, false, false, false]);
    expect([sum(), goesOn()]).toEqual(["No part is ticked.", false]);
    click("Pin block");
    expect([isTicked(box("All parts")), sum(), goesOn()]).toEqual(["in part", "1 of 4 parts, one file each.", true]);
  });

  it("T-PANEL-45 lets nobody tick a part without a body", async () => {
    await openList((project) => {
      project.parts = [{ id: LID, name: "Lid", features: [] }];
    });
    expect(boxes().map(({ disabled }) => disabled)).toEqual([true, true]);
    expect([lines(), sum(), goesOn()]).toEqual([[["All parts", false], ["Lid no body yet", false]], "No part is ticked.", false]);
  });

  it("T-PANEL-45 says which step is missing in the file of a part", async () => {
    const fake = await start({ prepare: fill });
    fake.statuses.set(IDS.hole, { type: "failed", code: "BUILD_FAILED", message: "the hole does not meet the part" });
    await changeAs(fake, "agent", [{ type: "delete_part", part: NOSE }]);
    await choose(EXPORT);
    expect(lines()[1]).toEqual(["Bracket plate without Hole 1, which failed", true]);
    expect(sum()).toBe("2 of 3 parts, one file each.");
  });

  it("T-PANEL-66 says which steps are switched off, before the export and after it", async () => {
    await openList((project) => {
      fill(project);
      project.parts[0]!.features.at(-1)!.off = true;
    });
    expect(lines()[1]).toEqual(["Bracket plate without Hole 1, which is switched off", true]);
    await answer("Export…");
    expect(text("status")).toContain(`Exported 3 STL files to ${FOLDER}. Hole 1 of Bracket plate is switched off.`);
  });

  it("T-PANEL-45 follows the project, and keeps what the user has chosen", async () => {
    const fake = await openList();
    click("Nose");
    await changeAs(fake, "agent", [
      { type: "rename_part", part: NOSE, name: "Nose cone" },
      { type: "delete_part", part: LID },
      { type: "add_part", id: id(702), name: "Fin" },
      choice([IDS.pin], false),
    ]);
    expect(lines()).toEqual([
      ["All parts", "in part"],
      ["Bracket plate", true],
      ["Pin block", false],
      ["Nose cone", false],
      ["Fin no body yet", false],
    ]);
    expect(sum()).toBe("1 of 4 parts, one file each.");
  });

  it("T-PANEL-45 follows the project where a tick was taken back", async () => {
    const fake = await openList();
    click("Nose");
    click("Nose");
    await changeAs(fake, "agent", [choice([NOSE], false)]);
    expect(isTicked(box("Nose"))).toBe(false);
    await answer("Export…");
    expect([fake.count("change_apply"), exported(fake)]).toEqual([0, [[IDS.bracket, IDS.pin]]]);
  });
});

describe("T-PANEL-45 the choice of the parts for STL files", () => {
  it("T-PANEL-45 is one step before the folder is asked for, and the next list shows it", async () => {
    const fake = await openList();
    const before = structuredClone(fake.project);
    click("Bracket plate");
    click("Nose");
    await answer("Export…");
    expect(callsOf(fake, "change_apply", "exchange_export_all").map(([command]) => command)).toEqual([
      "change_apply",
      "exchange_export_all",
    ]);
    expect(callsOf(fake, "exchange_export_all")).toEqual([
      ["exchange_export_all", { items: [{ type: "part", id: IDS.pin }], format: "stl", despiteProblems: false }],
    ]);
    const expected = structuredClone(before);
    for (const part of [expected.parts[0]!, expected.parts[2]!]) part.left_out_of_export = true;
    expect(fake.project).toEqual(expected);
    expect(fake.snapshot().undo).toEqual({ label: "Choose parts for STL files", actor: "user" });
    await choose(EXPORT);
    expect(lines().map(([, ticked]) => ticked)).toEqual(["in part", false, true, false, false]);
    await answer("Cancel");
    await act(() => backend.change.undo());
    expect(fake.project).toEqual(before);
  });

  it("T-PANEL-45 can add some parts and leave out others in the same step", async () => {
    const fake = await openList((project) => {
      fill(project);
      project.parts[1]!.left_out_of_export = true;
    });
    click("Pin block");
    click("Nose");
    await answer("Export…");
    expect(fake.applied).toEqual([
      { commands: [choice([IDS.pin], true), choice([NOSE], false)], label: "Choose parts for STL files" },
    ]);
    expect([leftOut(fake), exported(fake)]).toEqual([["Nose"], [[IDS.bracket, IDS.pin]]]);
  });

  it("T-PANEL-45 leaves a part without a body as it is, so that it is ticked once it has one", async () => {
    const fake = await openList();
    click("All parts");
    click("Pin block");
    await answer("Export…");
    expect([leftOut(fake), exported(fake)]).toEqual([["Bracket plate", "Nose"], [[IDS.pin]]]);
  });

  it("T-PANEL-45 sends nothing when all is as before", async () => {
    const fake = await openList();
    click("Pin block");
    click("Pin block");
    await answer("Export…");
    expect([fake.count("change_apply"), exported(fake)]).toEqual([0, [[IDS.bracket, IDS.pin, NOSE]]]);
  });

  it.each([
    ["Cancel", () => answer("Cancel")],
    ["Escape", async () => void fireEvent(dialog(), new Event("cancel", { cancelable: true }))],
  ])("T-PANEL-45 changes nothing with %s", async (_, giveUp) => {
    const fake = await openList();
    click("Nose");
    await giveUp();
    expect([question(), fake.count("change_apply"), exported(fake), leftOut(fake)]).toEqual([null, 0, [], []]);
  });

  it("T-PANEL-45 lets nobody tick anything that would be lost while the change waits", async () => {
    const fake = await openList();
    const goOn = holdBackChanges(fake);
    click("Nose");
    await answer("Export…");
    expect(boxes().every(({ disabled }) => disabled)).toBe(true);
    await goOn();
    expect(leftOut(fake)).toEqual(["Nose"]);
  });

  it("T-PANEL-45 does without a part that an agent deletes while the change waits", async () => {
    const fake = await openList();
    const goOn = holdBackChanges(fake);
    click("Nose");
    await answer("Export…");
    await changeAs(fake, "agent", [{ type: "delete_part", part: NOSE }]);
    await goOn();
    expect([question(), exported(fake)]).toEqual([null, [[IDS.bracket, IDS.pin]]]);
  });

  it("T-PANEL-45 asks for no folder when the user gives up while the change still waits", async () => {
    const fake = await openList();
    const goOn = holdBackChanges(fake);
    click("Nose");
    await answer("Export…");
    await answer("Cancel");
    await goOn();
    expect([question(), exported(fake), leftOut(fake)]).toEqual([null, [], ["Nose"]]);
  });

  it("T-PANEL-45 stays open and says why when the choice is refused", async () => {
    const fake = await openList();
    fake.refuse("change_apply", { code: "RECOVERY_PENDING", message: "unsaved work waits to be recovered" });
    click("Nose");
    await answer("Export…");
    expect(within(dialog()).getByRole("alert").textContent).toBe("Unsaved work waits to be recovered.");
    expect([isTicked(box("Nose")), exported(fake)]).toEqual([false, []]);
    fake.off("change_apply");
    await answer("Export…");
    expect([question(), leftOut(fake)]).toEqual([null, ["Nose"]]);
  });
});

describe("T-PANEL-46 the STL files of several parts", () => {
  it.each([
    ["one", ["Bracket plate", "Nose"], "Exported 1 STL file to C:\\Projects\\Bracket"],
    ["several", ["Nose"], "Exported 2 STL files to C:\\Projects\\Bracket"],
  ])("T-PANEL-46 are counted, with where they are: %s", async (_, unticked, said) => {
    await openList();
    for (const line of unticked) click(line);
    await answer("Export…");
    expect(question()).toBeNull();
    expect(text("status")).toContain(said);
  });

  it("T-PANEL-46 are not mentioned when no folder is chosen, but the choice stays", async () => {
    const fake = await openList();
    fake.on("exchange_export_all", () => null);
    click("Nose");
    await answer("Export…");
    expect([question(), shell.get().notice, leftOut(fake)]).toEqual([null, null, ["Nose"]]);
  });

  it("T-PANEL-46 go to another folder when the first is refused, for the same parts", async () => {
    const fake = await openList();
    click("Nose");
    const message = `${FOLDER}\\Pin block.stl could not be written: disk full`;
    fake.refuse("exchange_export_all", { code: "SAVE_FAILED", message });
    await answer("Export…");
    expect(title()).toBe("The STL files are not saved yet");
    expect(within(dialog()).getByRole("alert").textContent).toBe(`${message}.`);
    fake.off("exchange_export_all");
    await answer(AGAIN);
    expect(exported(fake)).toEqual([[IDS.bracket, IDS.pin], [IDS.bracket, IDS.pin]]);
    expect([question(), leftOut(fake)]).toEqual([null, ["Nose"]]);
    expect(text("status")).toContain(`Exported 2 STL files to ${FOLDER}`);
  });

  it("T-PANEL-46 do not blame the whole folder for a file that has turned up in it", async () => {
    const fake = await openList();
    fake.refuse("exchange_export_all", { code: "FILE_EXISTS", message: `${FOLDER}\\Nose.stl already exists` });
    await answer("Export…");
    expect(within(dialog()).getByRole("alert").textContent).toBe(`${FOLDER}\\Nose.stl already exists.`);
    expect(dialog().textContent).not.toContain("Only a folder whose files are all as allsmith saved them");
  });

  it.each([
    ["the kernel gives up on", "KERNEL_TIMEOUT", "Nose: the operation took too long"],
    ["has lost its body", "INVALID_ARGS", "Nose: the model has no geometry to export"],
  ] as const)("T-PANEL-46 name a part that %s, and the choice stays", async (_, code, message) => {
    const fake = await openList();
    const details = { target: { type: "model", id: { type: "part", id: NOSE } } };
    fake.refuse("exchange_export_all", { code, message, details });
    click("Pin block");
    await answer("Export…");
    expect(question()).toBeNull();
    expect(text("alert")).toContain(`${message}.`);
    expect(leftOut(fake)).toEqual(["Pin block"]);
  });
});
