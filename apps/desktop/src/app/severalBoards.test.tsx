import { act, fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { answer, callsOf, choose, dialog, onlyElectronics, start, text } from "../../test/support/app";
import { BOARD, board, CIRCUIT, loose } from "../../test/support/electronics";
import { holdBackChanges, turnTo } from "../../test/support/form";
import { lendSpaces } from "../../test/support/inSpace";
import { changeAs } from "../../test/support/open";
import { HOLES, OPEN, outline, problem, spoil, TOUCHING } from "../../test/support/problems";
import { box, click, isTicked, lines } from "../../test/support/ticks";
import type { FakeBackend } from "../dev/fakeBackend";
import { id } from "../dev/sample";
import type { BoardEdit, BoardOutline, Command, Exported, ExportItem, Problem, Project } from "../shared/contract";
import { backend } from "../shared/ipc/backend";
import { shell } from "./shell";

const FOR_JLCPCB = "Export boards for JLCPCB…";
const FACTORY = "Export boards as factory files…";
const FOLDER = "C:\\Projects\\Bracket";
const ESC = { type: "board", id: id(720) } as const;
const POWER = { type: "board", id: id(721) } as const;
const ALL = [BOARD.id, ESC.id, POWER.id];
const byUser = { on_board: true, in_bill: true, in_placement: false };
const plate = (): BoardOutline => ({ type: "own", shapes: [{ type: "rectangle", from: [0, 0], to: [20, 20] }] });

/** One with a circuit, one with loose parts that the user solders in part, and one without parts. */
function fill(project: Project): void {
  onlyElectronics()(project);
  project.boards[0]!.name = "Main";
  const parts = [loose(id(730), "J1", { value: "Battery", presence: byUser }), loose(id(731), "J2", { value: "Motor" })];
  project.boards.push(
    board(ESC.id, "ESC", { outline: plate(), loose: parts }),
    board(POWER.id, "Power", { outline: plate() }),
  );
}

async function openList(entry = FOR_JLCPCB, wrong: Partial<Record<string, Problem[]>> = {}, prepare = fill): Promise<FakeBackend> {
  lendSpaces();
  const fake = await start({ prepare });
  for (const item of [CIRCUIT, BOARD, ESC, POWER]) await spoil(fake, item, wrong[item.id] ?? []);
  await choose(entry);
  return fake;
}

const question = () => screen.queryByRole("dialog");
const title = () => within(dialog()).getByRole("heading", { level: 2 }).textContent;
const headings = () => within(dialog()).queryAllByRole("heading", { level: 3 }).map(({ textContent }) => textContent);
const said = () => (dialog().textContent ?? "").replaceAll("\u00a0", " ");
const sum = () => within(dialog()).getByText(/^\d+ of \d+ boards|^No board/).textContent;
const goesOn = () => !within(dialog()).getByRole<HTMLButtonElement>("button", { name: "Export…" }).disabled;
const partsButtons = () => within(dialog()).queryAllByRole("button", { name: /^Parts of/ }).map((one) => one.getAttribute("aria-label"));

type Asked = { items: ExportItem[]; format: string; despiteProblems: boolean };
const asked = (fake: FakeBackend) => callsOf(fake, "exchange_export_all").map(([, args]) => args as Asked);
const exported = (fake: FakeBackend) => asked(fake).map(({ items }) => items.map((item) => item.id));
const leftOut = ({ project }: FakeBackend) => project.boards.filter((one) => one.left_out_of_export).map(({ name }) => name);
const choice = (boards: string[], chosen: boolean): Command => {
  return { type: "choose_for_export", items: boards.map((one): ExportItem => ({ type: "board", id: one })), chosen };
};
const edit = (of: string, edits: BoardEdit[]): Command => ({ type: "edit_board", board: of, edits });

const MAIN_LINE = "Main JLCPCB solders 2 of 2 parts";
const ESC_LINE = "ESC JLCPCB solders 1 of 2 parts";
const POWER_LINE = "Power No parts for JLCPCB to solder";

describe("T-BOARDUI-21 the list of the boards to export", () => {
  it("T-BOARDUI-21 has a tick for each board, and says how many parts JLCPCB solders", async () => {
    const fake = await openList();
    expect(title()).toBe("Which boards do you want to export for JLCPCB?");
    expect(lines()).toEqual([
      ["All boards", true],
      [MAIN_LINE, true],
      [ESC_LINE, true],
      [POWER_LINE, true],
    ]);
    expect(partsButtons(), "there is nothing to choose on the last one").toEqual(["Parts of Main…", "Parts of ESC…"]);
    expect(sum()).toBe("3 of 3 boards, one folder each.");
    expect(document.activeElement?.textContent).toBe("Export…");
    expect(asked(fake)).toEqual([]);
  });

  it("T-BOARDUI-21 says nothing of parts for the factory files", async () => {
    const fake = await openList(FACTORY);
    expect(title()).toBe("Which boards do you want as factory files?");
    expect(lines()).toEqual([["All boards", true], ["Main", true], ["ESC", true], ["Power", true]]);
    expect([partsButtons(), sum()]).toEqual([[], "3 of 3 boards, one zip file each."]);
    expect(fake.count("query_jlcpcb_kinds")).toBe(0);
  });

  it("T-BOARDUI-21 says how many errors a board has, with those of its circuit", async () => {
    const wrong = { [CIRCUIT.id]: [TOUCHING], [BOARD.id]: [TOUCHING, OPEN, HOLES], [POWER.id]: [HOLES] };
    const fake = await openList(FACTORY, wrong);
    expect(lines().map(([line]) => line)).toEqual(["All boards", "Main 3 errors", "ESC", "Power"]);
    await spoil(fake, BOARD, []);
    expect(lines()[1]).toEqual(["Main 1 error", true]);
  });

  it("T-BOARDUI-21 is there whatever is open, as long as the project has a board", async () => {
    const isOffered = () =>
      [FOR_JLCPCB, FACTORY].map((entry) => {
        fireEvent.click(screen.getByRole("button", { name: "File" }));
        const isEnabled = screen.getByText(entry).closest("button")?.disabled === false;
        fireEvent.click(screen.getByRole("button", { name: "File" }));
        return isEnabled;
      });
    const fake = await start({ prepare: fill });
    await turnTo("Circuits");
    expect(isOffered()).toEqual([true, true]);
    await changeAs(fake, "agent", ALL.map((one) => ({ type: "delete_board", board: one })));
    expect(isOffered()).toEqual([false, false]);
  });

  it("T-BOARDUI-21 says why it does not know the parts of a board", async () => {
    await openList(FOR_JLCPCB, {}, (project) => {
      fill(project);
      project.boards[1]!.outline = { type: "none" };
    });
    expect(lines()[2]).toEqual(["ESC The board has no outline: nothing is drawn yet.", true]);
    expect(partsButtons()).toEqual(["Parts of Main…"]);
  });

  it("T-BOARDUI-21 counts along with every tick, also with the one for all", async () => {
    await openList(FACTORY);
    click("ESC");
    expect([isTicked(box("All boards")), sum()]).toEqual(["in part", "2 of 3 boards, one zip file each."]);
    click("All boards");
    click("All boards");
    expect([lines().map(([, ticked]) => ticked), sum(), goesOn()]).toEqual([[false, false, false, false], "No board is ticked.", false]);
  });

  it("T-BOARDUI-21 follows the project, and keeps what the user has chosen", async () => {
    const fake = await openList();
    click(MAIN_LINE);
    await changeAs(fake, "agent", [
      { type: "rename_board", board: BOARD.id, name: "Controller" },
      { type: "delete_board", board: POWER.id },
      edit(ESC.id, [{ type: "draw", areas: [], texts: [], drawings: [], loose: [loose(id(730), "J1", { value: "Battery" })] }]),
    ]);
    expect(lines()).toEqual([
      ["All boards", "in part"],
      ["Controller JLCPCB solders 2 of 2 parts", false],
      ["ESC JLCPCB solders 2 of 2 parts", true],
    ]);
    expect(sum()).toBe("1 of 2 boards, one folder each.");
  });

  it.each([
    [FOR_JLCPCB, "jlcpcb"],
    [FACTORY, "fabrication"],
  ])("T-BOARDUI-21 keeps the choice as one step before the folder is asked for: %s", async (entry, format) => {
    const fake = await openList(entry);
    const before = structuredClone(fake.project);
    click(entry === FACTORY ? "ESC" : ESC_LINE);
    await answer("Export…");
    const steps = callsOf(fake, "change_apply", "exchange_export_all").slice(-2);
    expect(steps).toEqual([
      ["change_apply", expect.objectContaining({ commands: [choice([ESC.id], false)], label: "Choose boards to export" })],
      ["exchange_export_all", { items: [BOARD, POWER], format, despiteProblems: false }],
    ]);
    if (question()) await answer("Close");
    for (const other of [FOR_JLCPCB, FACTORY]) {
      await choose(other);
      expect(lines().map(([, ticked]) => ticked), "one tick for both kinds of files").toEqual(["in part", true, false, true]);
      await answer("Cancel");
    }
    await act(() => backend.change.undo());
    expect(fake.project).toEqual(before);
  });

  it("T-BOARDUI-21 sends nothing when all is as before", async () => {
    const fake = await openList(FACTORY);
    const changes = fake.count("change_apply");
    click("ESC");
    click("ESC");
    await answer("Export…");
    expect([fake.count("change_apply") - changes, exported(fake)]).toEqual([0, [ALL]]);
  });

  it.each([
    ["Cancel", () => answer("Cancel")],
    ["Escape", async () => void fireEvent(dialog(), new Event("cancel", { cancelable: true }))],
  ])("T-BOARDUI-21 changes nothing with %s", async (_, giveUp) => {
    const fake = await openList();
    click(ESC_LINE);
    await giveUp();
    expect([question(), asked(fake), leftOut(fake)]).toEqual([null, [], []]);
  });

  it("T-BOARDUI-21 stays open and says why when the choice is refused", async () => {
    const fake = await openList(FACTORY);
    const message = "the router is working on ESC, so neither the board nor its schematic can change";
    fake.refuse("change_apply", { code: "BOARD_BUSY", message });
    click("ESC");
    await answer("Export…");
    expect(within(dialog()).getByRole("alert").textContent).toBe(`T${message.slice(1)}.`);
    expect([lines()[2], asked(fake)]).toEqual([["ESC", false], []]);
    fake.off("change_apply");
    await answer("Export…");
    expect(exported(fake)).toEqual([[BOARD.id, POWER.id]]);
  });

  it("T-BOARDUI-21 asks for no folder when the user gives up while the change still waits", async () => {
    const fake = await openList();
    const goOn = holdBackChanges(fake);
    click(ESC_LINE);
    await answer("Export…");
    await answer("Cancel");
    await goOn();
    expect([question(), asked(fake), leftOut(fake)]).toEqual([null, [], ["ESC"]]);
  });
});

describe("T-BOARDUI-22 the parts of each board", () => {
  const open = (name: string) => answer(`Parts of ${name}…`);
  const J1 = "Battery MountingHole J1";
  const J2 = "Motor MountingHole J2";
  const soldered = ({ project }: FakeBackend, of: string) =>
    project.boards.find((one) => one.id === of)!.loose.filter(({ presence }) => presence.in_placement).map(({ reference }) => reference);

  it("T-BOARDUI-22 are chosen in their own list, which leads back to the boards", async () => {
    const fake = await openList();
    click(POWER_LINE);
    await open("ESC");
    expect(title()).toBe("Which parts of ESC should JLCPCB solder?");
    expect(lines()).toEqual([[J1, false], [J2, true]]);
    expect(document.activeElement?.textContent).toBe("OK");
    click(J1);
    await answer("OK");
    expect(fake.snapshot().undo).toEqual({ label: "Choose parts for JLCPCB", actor: "user" });
    expect([soldered(fake, ESC.id), leftOut(fake), asked(fake)]).toEqual([["J1", "J2"], [], []]);
    expect(lines(), "the ticks of the boards are as before").toEqual([
      ["All boards", "in part"],
      [MAIN_LINE, true],
      ["ESC JLCPCB solders 2 of 2 parts", true],
      [POWER_LINE, false],
    ]);
  });

  it("T-BOARDUI-22 can be chosen for one board after the other", async () => {
    const fake = await openList();
    await open("Main");
    click("M3 MountingHole H1");
    await answer("OK");
    await open("ESC");
    click(J2);
    await answer("OK");
    expect(lines().slice(1, 3).map(([line]) => line)).toEqual(["Main JLCPCB solders 1 of 2 parts", "ESC JLCPCB solders 0 of 2 parts"]);
    await answer("Export…");
    expect([soldered(fake, BOARD.id), soldered(fake, ESC.id), exported(fake)]).toEqual([[], [], [ALL]]);
  });

  it.each([
    ["Cancel", () => answer("Cancel")],
    ["Escape", async () => void fireEvent(dialog(), new Event("cancel", { cancelable: true }))],
  ])("T-BOARDUI-22 stay as they are with %s", async (_, giveUp) => {
    const fake = await openList();
    const changes = fake.count("change_apply");
    await open("ESC");
    click(J1);
    await giveUp();
    expect(title()).toBe("Which boards do you want to export for JLCPCB?");
    expect([lines()[2], fake.count("change_apply") - changes]).toEqual([[ESC_LINE, true], 0]);
    await open("ESC");
    expect(isTicked(box(J1)), "what was given up does not come back").toBe(false);
  });

  it("T-BOARDUI-22 are confirmed with a double click that presses nothing in the list below", async () => {
    const fake = await openList();
    await open("ESC");
    const ok = within(dialog()).getByRole("button", { name: "OK" });
    await act(async () => void fireEvent.click(ok, { detail: 1 }));
    expect(title()).toBe("Which boards do you want to export for JLCPCB?");
    fireEvent.click(within(dialog()).getByRole("button", { name: "Export…" }), { detail: 2 });
    expect([title(), asked(fake)]).toEqual(["Which boards do you want to export for JLCPCB?", []]);
  });

  it("T-BOARDUI-22 say why when the choice is refused", async () => {
    const fake = await openList();
    await open("ESC");
    fake.refuse("change_apply", { code: "BOARD_BUSY", message: "the router works on this board" });
    click(J1);
    await answer("OK");
    expect(within(dialog()).getByRole("alert").textContent).toBe("The router works on this board.");
    expect(isTicked(box(J1))).toBe(true);
    fake.off("change_apply");
    await answer("OK");
    expect(lines()[2]).toEqual(["ESC JLCPCB solders 2 of 2 parts", true]);
  });

  it("T-BOARDUI-22 say when the board has another name or is gone, and lead back to the others", async () => {
    const fake = await openList();
    await open("ESC");
    await changeAs(fake, "agent", [{ type: "rename_board", board: ESC.id, name: "Motor driver" }]);
    expect(title()).toBe("Which parts of Motor driver should JLCPCB solder?");
    await changeAs(fake, "agent", [{ type: "delete_board", board: ESC.id }]);
    expect(title()).toBe("Which parts of this board should JLCPCB solder?");
    expect(within(dialog()).getByRole("alert").textContent).toBe("That item no longer exists.");
    await answer("Cancel");
    expect(lines().map(([line]) => line)).toEqual(["All boards", MAIN_LINE, POWER_LINE]);
  });
});

describe("T-BOARDUI-23 boards with errors that are exported together", () => {
  const errors = () => within(dialog()).getAllByRole("listitem").map(({ textContent }) => textContent);
  const PIN = { ...OPEN, text: "pin 2 of R1 is not connected" };

  it("T-BOARDUI-23 are asked about once, each with its errors", async () => {
    const fake = await openList(FACTORY, { [CIRCUIT.id]: [PIN], [BOARD.id]: [HOLES], [POWER.id]: [TOUCHING, OPEN] });
    await answer("Export…");
    expect(title()).toBe("2 boards have errors");
    expect(headings()).toEqual(["Main: 1 error", "Power: 2 errors"]);
    expect(errors()).toEqual([
      "Open connectionPin 2 of R1 is not connected.",
      "Copper too closeThe track of LED touches R1.",
      "Open connectionR1 still has to be connected to R2.",
    ]);
    await answer("Export anyway");
    expect(asked(fake).map(({ despiteProblems }) => despiteProblems)).toEqual([false, true]);
    expect([question(), exported(fake)]).toEqual([null, [ALL, ALL]]);
  });

  it("T-BOARDUI-23 are named when it is only one of them", async () => {
    const fake = await openList(FOR_JLCPCB, { [ESC.id]: [TOUCHING] });
    await answer("Export…");
    expect([title(), errors()]).toEqual(["ESC has 1 error", ["Copper too closeThe track of LED touches R1."]]);
    await answer("Cancel");
    expect([question(), asked(fake).length]).toEqual([null, 1]);
  });

  it("T-BOARDUI-23 say how many errors there are beyond the first ones of each", async () => {
    const many = Array.from({ length: 32 }, (_, index) => problem({ items: [`track:${index}`], text: `track ${index}` }));
    await openList(FACTORY, { [BOARD.id]: many, [ESC.id]: many.slice(0, 5) });
    await answer("Export…");
    expect(headings()).toEqual(["Main: 32 errors", "ESC: 5 errors"]);
    expect(errors()).toHaveLength(10);
    expect(within(dialog()).getAllByText(/^and \d+ more$/).map(({ textContent }) => textContent)).toEqual(["and 27 more"]);
  });

  it.each<[string, string, Partial<Record<string, Problem[]>>]>([
    ["the first of them", "Main", { [BOARD.id]: [TOUCHING], [ESC.id]: [OPEN] }],
    ["its circuit when only that has errors", "Blinker", { [CIRCUIT.id]: [TOUCHING], [ESC.id]: [OPEN] }],
  ])("T-BOARDUI-23 lead to the problems of %s", async (_, name, wrong) => {
    const fake = await openList(FACTORY, wrong);
    await answer("Export…");
    await answer("Show problems");
    expect([question(), asked(fake).length]).toEqual([null, 1]);
    expect(screen.getByRole("button", { name }).getAttribute("aria-current")).toBe("true");
    expect(outline().slice(0, 2)).toEqual(["Errors (1)", "Copper too close 1"]);
  });

  it("T-BOARDUI-23 are asked about when the errors have turned up while the list was open", async () => {
    const fake = await openList();
    await spoil(fake, ESC, [TOUCHING]);
    expect(lines()[2]).toEqual(["ESC 1 error JLCPCB solders 1 of 2 parts", true]);
    await answer("Export…");
    expect(title()).toBe("ESC has 1 error");
  });
});

describe("T-BOARDUI-24 the files of several boards", () => {
  const files = (name: string, content: Partial<Exported> = {}): Exported => ({
    path: `D:\\orders\\${name}`,
    unknown_heights: [],
    boxes: [],
    left_out: [],
    without_number: [],
    by_hand: [],
    copper: { outer: { thickness: 0.035, ounces: 1 }, inner: null },
    too_fine: { total: 0, worst: [] },
    switched_off: [],
    ...content,
  });
  const finishWith = (fake: FakeBackend, all: Exported[]) =>
    fake.on("exchange_export_all", () => ({ folder: "D:\\orders", exported: all }));
  const fourLayers = { outer: { thickness: 0.07, ounces: 2 }, inner: { thickness: 0.105, ounces: null } };

  it("T-BOARDUI-24 are told about in one message for JLCPCB, with what each board needs", async () => {
    const fake = await openList();
    const narrow = { total: 7, worst: [problem({ text: "the track of LED is too narrow" })] };
    finishWith(fake, [
      files("Main JLCPCB", { without_number: ["R1", "R2"], by_hand: ["C24"] }),
      files("ESC JLCPCB", { copper: fourLayers, too_fine: narrow }),
      files("Power JLCPCB"),
    ]);
    await answer("Export…");
    expect(title()).toBe("The files for JLCPCB are ready");
    expect(headings()).toEqual([
      "Main JLCPCB",
      "ESC JLCPCB",
      "7 places are too fine for the copper that JLCPCB has",
      "Power JLCPCB",
      "What you can do",
      "Before you pay",
    ]);
    const facts = [...dialog().querySelectorAll("dl")].map((list) =>
      [...list.querySelectorAll("dt")].map((term) => [term.textContent, term.nextElementSibling?.textContent?.replaceAll("\u00a0", " ")]),
    );
    expect(facts).toEqual([
      [["Copper", "1 oz copper"], ["Without an order number", "R1 and R2"], ["You buy and solder yourself", "C24"]],
      [["Copper", "2 oz copper outside"]],
      [["Copper", "1 oz copper"]],
    ]);
    expect(said()).toContain("D:\\orders");
    expect(said()).toContain("JLCPCB has no copper as thick as the 105 µm that this board has inside.");
    expect(said()).toContain("The track of LED is too narrow.and 6 more");
    const widen = "Make these tracks and gaps wider, or choose thinner copper in Board setup > Layers.";
    for (const once of ["another manufacturer", widen, "LCSC Part #", "Check that each part lies"]) {
      expect(said().split(once), once).toHaveLength(2);
    }
    await answer("Close");
    expect(question()).toBeNull();
  });

  it("T-BOARDUI-24 give no advice that nobody needs", async () => {
    finishWith(await openList(), [files("Main JLCPCB"), files("ESC JLCPCB"), files("Power JLCPCB")]);
    await answer("Export…");
    expect(headings()).toEqual(["Main JLCPCB", "ESC JLCPCB", "Power JLCPCB", "Before you pay"]);
  });

  it("T-BOARDUI-24 say for which boards thinner copper would help", async () => {
    const too_fine = { total: 1, worst: [problem({ text: "the track of LED is too narrow" })] };
    const thick = { copper: { outer: { thickness: 0.07, ounces: 2 }, inner: null }, too_fine };
    finishWith(await openList(), [files("Main JLCPCB", { too_fine }), files("ESC JLCPCB", thick), files("Power JLCPCB", thick)]);
    await answer("Export…");
    const how = "Make these tracks and gaps wider, or choose thinner copper for ESC JLCPCB and Power JLCPCB in Board setup > Layers.";
    expect(said()).toContain(how);
  });

  it("T-BOARDUI-24 tell boards of the same name apart, as their files do", async () => {
    const fake = await openList();
    finishWith(fake, [files("ESC JLCPCB"), files("ESC (2) JLCPCB", { copper: fourLayers })]);
    await answer("Export…");
    expect(headings().slice(0, 2)).toEqual(["ESC JLCPCB", "ESC (2) JLCPCB"]);
    await answer("Close");
    await choose(FACTORY);
    finishWith(fake, [files("ESC.zip"), files("ESC (2).zip", { copper: fourLayers })]);
    await answer("Export…");
    const toOrder = "Order ESC.zip with 35 µm (1 oz) copper, ESC (2).zip with 70 µm (2 oz) copper outside and 105 µm (3 oz) inside.";
    expect(text("status").replaceAll("\u00a0", " ")).toContain(toOrder);
  });

  it("T-BOARDUI-24 are told about as usual when it is only one board", async () => {
    const fake = await openList();
    click("All boards");
    click("All boards");
    click(ESC_LINE);
    finishWith(fake, [files("ESC JLCPCB")]);
    await answer("Export…");
    expect(headings()).toEqual(["Copper", "Before you pay"]);
    expect(said()).toContain("D:\\orders\\ESC JLCPCBUpload gerbers.zip for the board.");
    await answer("Close");
    await choose(FACTORY);
    finishWith(fake, [files("ESC.zip")]);
    await answer("Export…");
    expect(text("status").replaceAll("\u00a0", " ")).toContain("Exported to D:\\orders\\ESC.zip. Order the board with 35 µm (1 oz) copper.");
  });

  it.each<[string, Exported[], string]>([
    ["the same copper", [files("Main.zip"), files("ESC.zip"), files("Power.zip")], "Order them with 35 µm (1 oz) copper."],
    [
      "different copper",
      [files("Main.zip"), files("ESC.zip", { copper: fourLayers }), files("Power.zip")],
      "Order Main.zip and Power.zip with 35 µm (1 oz) copper, ESC.zip with 70 µm (2 oz) copper outside and 105 µm (3 oz) inside.",
    ],
  ])("T-BOARDUI-24 say what to order as factory files with %s", async (_, all, toOrder) => {
    finishWith(await openList(FACTORY), all);
    await answer("Export…");
    expect(question()).toBeNull();
    expect(text("status").replaceAll("\u00a0", " ")).toContain(`Exported 3 boards to D:\\orders. ${toOrder}`);
  });

  it.each([
    [FOR_JLCPCB, "The files for JLCPCB are not saved yet", "The files for JLCPCB are ready"],
    [FACTORY, "The factory files are not saved yet", undefined],
  ])("T-BOARDUI-24 go to another folder when the first is refused, for the same boards: %s", async (entry, heading, ready) => {
    const fake = await openList(entry, { [ESC.id]: [TOUCHING] });
    click(entry === FACTORY ? "Power" : POWER_LINE);
    await answer("Export…");
    const message = `${FOLDER}\\ESC JLCPCB holds files that somebody else has added or changed: order 1234.pdf`;
    fake.refuse("exchange_export_all", { code: "FILE_EXISTS", message, details: { foreign: ["order 1234.pdf"] } });
    await answer("Export anyway");
    expect(title()).toBe(heading);
    expect(within(dialog()).getByRole("alert").textContent).toBe(`${message}.`);
    expect(said()).toContain("Only a folder whose files are all as allsmith saved them can be replaced.");
    fake.off("exchange_export_all");
    await answer("Choose another folder…");
    expect(exported(fake)).toEqual([[BOARD.id, ESC.id], [BOARD.id, ESC.id], [BOARD.id, ESC.id]]);
    expect(asked(fake).map(({ despiteProblems }) => despiteProblems)).toEqual([false, true, true]);
    expect(question() ? title() : undefined).toBe(ready);
  });

  it("T-BOARDUI-24 say what is there already when a later one cannot be written", async () => {
    const fake = await openList();
    const message = `could not access ${FOLDER}\\ESC JLCPCB: the file is in use`;
    const refuse = (details: unknown) => fake.refuse("exchange_export_all", { code: "SAVE_FAILED", message, details });
    refuse({ written: ["Main JLCPCB"] });
    await answer("Export…");
    expect(said()).toContain("the file is in use.Already written: Main JLCPCB.");
    refuse(null);
    await answer("Choose another folder…");
    expect(said()).toContain("the file is in use.Cancel");
  });

  it("T-BOARDUI-24 are not mentioned when no folder is chosen, but the choice stays", async () => {
    const fake = await openList();
    fake.on("exchange_export_all", () => null);
    click(ESC_LINE);
    await answer("Export…");
    expect([question(), shell.get().notice, leftOut(fake)]).toEqual([null, null, ["ESC"]]);
  });

  it("T-BOARDUI-24 name a board that cannot be made", async () => {
    await openList(FACTORY, {}, (project) => {
      fill(project);
      project.boards[1]!.outline = { type: "none" };
    });
    await answer("Export…");
    expect(question()).toBeNull();
    expect(text("alert")).toContain("ESC: the board has no outline: nothing is drawn yet.");
  });
});
