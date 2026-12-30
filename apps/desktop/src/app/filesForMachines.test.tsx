import { act, fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { answer, callsOf, choose, dialog, onlyElectronics, start, text } from "../../test/support/app";
import { pick, pickOn, press, turnTo } from "../../test/support/form";
import { lendSpaces } from "../../test/support/inSpace";
import { settle } from "../../test/support/open";
import { click, lines } from "../../test/support/ticks";
import type { FakeBackend } from "../dev/fakeBackend";
import { id, IDS } from "../dev/sample";
import type { Project } from "../shared/contract";
import { startTask } from "../shared/state/workspace";
import { shell } from "./shell";

const CUTTING = "Export cutting file…";
const PRINTING = "Export parts as a 3MF file…";
const FOLDER = "C:\\Projects\\Bracket";
const WHAT_TO_SELECT = "Select a flat face of the part, or a sketch in the list of steps, and choose this again.";
/** Faces of the bracket's plate, by their places. */
const [TOP, RIGHT, WALL_OF_HOLE] = [1, 3, 6];

const cut = (fake: FakeBackend) => callsOf(fake, "exchange_export_cutting").map(([, args]) => args);
const printed = (fake: FakeBackend) => callsOf(fake, "exchange_export_printing").map(([, args]) => args);
const switchHoleOff = (project: Project) => void (project.parts[0]!.features.at(-1)!.off = true);

function isOffered(entry: string): boolean {
  press("File");
  const isEnabled = screen.getByText(entry).closest("button")?.disabled === false;
  press("File");
  return isEnabled;
}

async function chooseInMenu(): Promise<void> {
  fireEvent.click(screen.getByRole("menuitem", { name: CUTTING }));
  await settle();
}

describe("T-PANEL-74 a cutting file", () => {
  it.each([
    ["the upper face", TOP, "80\u00a0mm × 50\u00a0mm"],
    ["a side", RIGHT, "50\u00a0mm × 12\u00a0mm"],
  ])("T-PANEL-74 has the flat face that is selected, and tells its size: %s", async (_, index, size) => {
    const fake = await start();
    const face = await pick(IDS.bracket, "face", index);
    await choose(CUTTING);
    expect(cut(fake)).toEqual([{ shape: { type: "face", part: IDS.bracket, face } }]);
    const said = `Exported to ${FOLDER}\\Bracket plate.dxf. The shape is ${size}, and the file is in millimetres.`;
    expect(text("status")).toContain(said);
  });

  it("T-PANEL-74 is in millimetres, also when the project is not", async () => {
    await start({ prepare: (project) => void (project.units = "inches") });
    await pick(IDS.bracket, "face", TOP);
    await choose(CUTTING);
    expect(text("status")).toContain("The shape is 3.1496\u00a0in × 1.9685\u00a0in, and the file is in millimetres");
  });

  it.each([
    ["nothing is", async () => undefined],
    ["a round face is", () => pick(IDS.bracket, "face", WALL_OF_HOLE)],
    ["an edge is", () => pick(IDS.bracket, "edge", 0)],
    [
      "two faces are",
      async () => {
        await pick(IDS.bracket, "face", TOP);
        await pickOn({ part: IDS.bracket }, "face", RIGHT, null, true);
      },
    ],
    ["a step without lines is", async () => press("Plate")],
  ])("T-PANEL-74 says what to select while %s selected", async (_, select) => {
    const fake = await start();
    await select();
    await choose(CUTTING);
    expect(cut(fake)).toEqual([]);
    expect(text("alert")).toContain(WHAT_TO_SELECT);
  });

  it.each([
    ["is selected", () => press("Sketch 1"), () => choose(CUTTING)],
    ["is open", () => act(() => startTask({ type: "sketch", feature: IDS.outline })), () => choose(CUTTING)],
    ["has its menu open", () => press("More for Sketch 1"), chooseInMenu],
  ])("T-PANEL-74 has the sketch that %s", async (_, prepare, order) => {
    const fake = await start();
    prepare();
    await order();
    expect(cut(fake)).toEqual([{ shape: { type: "sketch", part: IDS.bracket, sketch: IDS.outline } }]);
    expect(text("status")).toContain(`${FOLDER}\\Bracket plate Sketch 1.dxf. The shape is 80\u00a0mm × 50\u00a0mm`);
  });

  it("T-PANEL-74 is offered in the menu of sketches only, and only with an open part", async () => {
    await start();
    press("More for Plate");
    expect(screen.queryByRole("menuitem", { name: CUTTING })).toBeNull();
    press("More for Plate");
    expect(isOffered(CUTTING)).toBe(true);
    await turnTo("Drawings");
    expect([isOffered(CUTTING), isOffered(PRINTING)]).toEqual([false, true]);
  });

  it("T-PANEL-74 names the steps that are switched off", async () => {
    await start({ prepare: switchHoleOff });
    await pick(IDS.bracket, "face", TOP);
    await choose(CUTTING);
    expect(text("status")).toContain("in millimetres. Hole 1 of Bracket plate is switched off.");
  });

  it("T-PANEL-74 is not mentioned when no file is chosen, and a refusal is told", async () => {
    const fake = await start();
    press("Sketch 1");
    fake.on("exchange_export_cutting", () => null);
    await choose(CUTTING);
    expect(shell.get().notice).toBeNull();
    fake.refuse("exchange_export_cutting", { code: "INVALID_ARGS", message: "the outline is open at 10, 0" });
    await choose(CUTTING);
    expect(text("alert")).toContain("The outline is open at 10, 0.");
  });
});

describe("T-PANEL-74 a 3MF file", () => {
  /** With a third part that is only begun. */
  async function open(prepare: (project: Project) => void = () => undefined): Promise<FakeBackend> {
    lendSpaces();
    const fake = await start({
      prepare: (project) => {
        project.parts.push({ id: id(701), name: "Lid", features: [] });
        prepare(project);
      },
    });
    await choose(PRINTING);
    return fake;
  }

  it("T-PANEL-74 has all ticked parts", async () => {
    const fake = await open();
    expect(within(dialog()).getByRole("heading", { level: 2 }).textContent).toBe("Which parts do you want in the 3MF file?");
    expect(within(dialog()).getByText("2 of 3 parts, in one file.")).toBeDefined();
    await answer("Export…");
    expect([printed(fake), fake.count("change_apply")]).toEqual([[{ parts: [IDS.bracket, IDS.pin] }], 0]);
    expect(text("status")).toContain(`Exported 2 parts to ${FOLDER}\\${fake.project.name}.3mf`);
  });

  it("T-PANEL-74 shares its ticks with the STL files", async () => {
    const fake = await open();
    click("Pin block");
    await answer("Export…");
    expect(printed(fake)).toEqual([{ parts: [IDS.bracket] }]);
    expect(text("status")).toContain(`Exported 1 part to ${FOLDER}\\Bracket plate.3mf`);
    expect(fake.snapshot().undo?.label).toBe("Choose parts to export");
    await choose("Export parts as STL files…");
    expect(lines().map(([, ticked]) => ticked)).toEqual(["in part", true, false, false]);
  });

  it("T-PANEL-74 names the steps that are switched off, and a part that cannot be printed", async () => {
    const fake = await open(switchHoleOff);
    await answer("Export…");
    expect(text("status")).toContain(".3mf. Hole 1 of Bracket plate is switched off.");
    fake.refuse("exchange_export_printing", { code: "BUILD_FAILED", message: "the surface of Pin block is not closed" });
    await choose(PRINTING);
    await answer("Export…");
    expect(text("alert")).toContain("The surface of Pin block is not closed.");
  });

  it("T-PANEL-74 is not offered without parts", async () => {
    await start({ prepare: onlyElectronics() });
    expect(isOffered(PRINTING)).toBe(false);
  });
});
