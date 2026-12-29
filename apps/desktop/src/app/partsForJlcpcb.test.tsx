import { act, fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { answer, callsOf, choose, dialog, onlyElectronics, start } from "../../test/support/app";
import { BOARD, CIRCUIT, component, ITEMS, placement } from "../../test/support/electronics";
import { holdBackChanges, turnTo } from "../../test/support/form";
import { changeAs } from "../../test/support/open";
import { spoil, TOUCHING } from "../../test/support/problems";
import type { FakeBackend } from "../dev/fakeBackend";
import { id } from "../dev/sample";
import type { Component, Problem, Project } from "../shared/contract";
import { backend } from "../shared/ipc/backend";

const EXPORT = "Export for JLCPCB…";
const PARTS = { r3: id(610), r4: id(611), j1: id(612), j2: id(613), c24: id(614) };
const NUMBER = { "LCSC Part #": "C25804" };
const byUser = { on_board: true, in_bill: true, in_placement: false };

/** Three resistors, a plug for each of two motors, a capacitor that the user solders, and a hole without a component. */
function fill(project: Project): void {
  onlyElectronics()(project);
  const [circuit] = project.circuits;
  const [board] = project.boards;
  const [resistor] = circuit!.components.splice(2, 1);
  const added = [
    { ...resistor!, fields: NUMBER },
    component(PARTS.r3, "R3", { fields: NUMBER }),
    component(PARTS.r4, "R4", { fields: NUMBER }),
    component(PARTS.j1, "J1", { value: "Motors" }),
    component(PARTS.j2, "J2", { value: "Motors" }),
    component(PARTS.c24, "C24", { value: "1000u 35V", presence: byUser }),
  ];
  circuit!.components.push(...added);
  board!.placements = added.map(({ id: of }, index) => placement(of, 5 + 6 * index, 15));
}

async function openList(ofBoard: Problem[] = [], prepare = fill): Promise<FakeBackend> {
  const fake = await start({ prepare });
  await spoil(fake, CIRCUIT, []);
  await spoil(fake, BOARD, ofBoard);
  await turnTo("Boards");
  await choose(EXPORT);
  return fake;
}

const question = () => screen.queryByRole("dialog");
const title = () => within(dialog()).getByRole("heading", { level: 2 }).textContent;
const boxes = () => within(dialog()).getAllByRole<HTMLInputElement>("checkbox");
const box = (line: string) => within(dialog()).getByRole<HTMLInputElement>("checkbox", { name: line });
const isTicked = ({ checked, indeterminate }: HTMLInputElement) => (indeterminate ? "in part" : checked);
const lines = () => boxes().map((one) => [one.closest("label")?.textContent?.replace(/\s+/g, " "), isTicked(one)]);
const sum = () => within(dialog()).getByText(/ parts\./).textContent;
const click = (line: string) => fireEvent.click(box(line));

const CAPACITOR = "1000u 35V R_0603 C24";
const HOLE = "M3 MountingHole H1";
const PLUGS = "Motors R_0603 J1 and J2";
const RESISTORS = "10k R_0603 LCSC C25804 R1, R3 and R4";

const partsOf = ({ circuits, boards }: Project) => [...circuits[0]!.components, ...boards[0]!.loose];

/** The parts that are not in the placement list. */
const leftOut = ({ project }: FakeBackend): string[] =>
  partsOf(project).filter(({ presence }) => !presence.in_placement).map(({ reference }) => reference).toSorted();

const change = (fake: FakeBackend, of: string, content: Partial<Component>) => {
  const { reference, value, footprint, fitted, presence, fields } = fake.project.circuits[0]!.components.find((one) => one.id === of)!;
  const details = { reference, value, footprint, fitted, presence, fields, ...content };
  return changeAs(fake, "agent", [{ type: "edit_circuit", circuit: ITEMS.circuit, edits: [{ type: "set_details", component: of, details }] }]);
};

describe("T-BOARDUI-19 the list of the parts that JLCPCB solders", () => {
  it("T-BOARDUI-19 has a line for each kind, and says who solders the rest", async () => {
    const fake = await openList();
    expect(title()).toBe("Which parts should JLCPCB solder?");
    expect(lines()).toEqual([
      [CAPACITOR, false],
      [HOLE, true],
      [PLUGS, true],
      [RESISTORS, true],
    ]);
    expect(sum()).toBe("JLCPCB solders 6 of 7 parts. You buy and solder C24 yourself.");
    expect(document.activeElement?.textContent).toBe("Export…");
    expect(fake.count("exchange_export")).toBe(0);
  });

  it("T-BOARDUI-19 counts along with every tick", async () => {
    await openList();
    click(PLUGS);
    expect([isTicked(box(PLUGS)), sum()]).toEqual([false, "JLCPCB solders 4 of 7 parts. You buy and solder C24, J1 and J2 yourself."]);
    click(HOLE);
    click(RESISTORS);
    expect(sum()).toBe("JLCPCB solders 0 of 7 parts. You buy and solder C24, H1 and 5 more yourself.");
    for (const line of [CAPACITOR, HOLE, PLUGS, RESISTORS]) click(line);
    expect([lines().every(([, ticked]) => ticked === true), sum()]).toEqual([true, "JLCPCB solders 7 of 7 parts."]);
  });

  it("T-BOARDUI-19 shows a kind that is ticked in part, and a click ticks it all", async () => {
    await openList([], (project) => {
      fill(project);
      project.circuits[0]!.components.find(({ reference }) => reference === "R3")!.presence = byUser;
    });
    expect([isTicked(box(RESISTORS)), sum()]).toEqual(["in part", "JLCPCB solders 5 of 7 parts. You buy and solder C24 and R3 yourself."]);
    click(RESISTORS);
    expect([isTicked(box(RESISTORS)), sum()]).toEqual([true, "JLCPCB solders 6 of 7 parts. You buy and solder C24 yourself."]);
    click(RESISTORS);
    expect(isTicked(box(RESISTORS))).toBe(false);
  });

  it("T-BOARDUI-19 is left out on a board without such parts", async () => {
    const fake = await openList([], (project) => {
      fill(project);
      Object.assign(project.boards[0]!, { placements: [], loose: [] });
    });
    expect([fake.count("exchange_export"), title()]).toEqual([1, "The files for JLCPCB are ready"]);
  });

  it("T-BOARDUI-19 comes after the question about errors, and only if the user goes on", async () => {
    await openList([TOUCHING]);
    expect(title()).toBe("This board has 1 error");
    await answer("Cancel");
    expect(question()).toBeNull();
    await choose(EXPORT);
    await answer("Export anyway");
    expect([title(), boxes().length]).toEqual(["Which parts should JLCPCB solder?", 4]);
    fireEvent.click(box(PLUGS), { detail: 2 });
    expect(isTicked(box(PLUGS)), "a double click on the button before is not meant for a part").toBe(true);
    await answer("Export…");
    expect(title(), "nobody is asked twice").toBe("The files for JLCPCB are ready");
  });

  it("T-BOARDUI-19 follows the project, and keeps what the user has chosen", async () => {
    const fake = await openList();
    click(PLUGS);
    await change(fake, PARTS.j2, { value: "Battery" });
    expect(lines()).toEqual([
      [CAPACITOR, false],
      [HOLE, true],
      ["Motors R_0603 J1", false],
      ["Battery R_0603 J2", false],
      [RESISTORS, true],
    ]);
    await change(fake, PARTS.c24, { presence: { ...byUser, in_placement: true } });
    expect([isTicked(box(CAPACITOR)), sum()]).toEqual([true, "JLCPCB solders 5 of 7 parts. You buy and solder J1 and J2 yourself."]);
  });

  it("T-BOARDUI-19 follows the project where a tick was taken back", async () => {
    const fake = await openList();
    click(PLUGS);
    click(PLUGS);
    await change(fake, PARTS.j1, { presence: byUser });
    expect([isTicked(box(PLUGS)), sum()]).toEqual(["in part", "JLCPCB solders 5 of 7 parts. You buy and solder C24 and J1 yourself."]);
    await answer("Export…");
    expect([fake.count("change_apply"), leftOut(fake)]).toEqual([0, ["C24", "J1"]]);
  });

  it("T-BOARDUI-19 keeps the focus on a line whose value somebody changes", async () => {
    const fake = await openList();
    box(CAPACITOR).focus();
    await change(fake, PARTS.c24, { value: "470u 35V" });
    expect(document.activeElement).toBe(box("470u 35V R_0603 C24"));
  });

  it("T-BOARDUI-19 says when the board is gone", async () => {
    const fake = await openList();
    await changeAs(fake, "agent", [{ type: "delete_board", board: BOARD.id }]);
    expect(within(dialog()).getByRole("alert").textContent).toBe("That item no longer exists.");
    expect(within(dialog()).getByRole<HTMLButtonElement>("button", { name: "Export…" }).disabled).toBe(true);
    await answer("Cancel");
    expect(question()).toBeNull();
  });
});

describe("T-BOARDUI-20 the choice of the parts that JLCPCB solders", () => {
  it("T-BOARDUI-20 changes exactly these parts as one step, before the folder is asked for", async () => {
    const fake = await openList();
    const [before, expected] = [structuredClone(fake.project), structuredClone(fake.project)];
    const byHand = ["H1", "R1", "R3", "R4"];
    for (const part of partsOf(expected)) part.presence = { ...part.presence, in_placement: !byHand.includes(part.reference) };
    click(RESISTORS);
    click(HOLE);
    click(CAPACITOR);
    await answer("Export…");
    expect(callsOf(fake, "change_apply", "exchange_export").map(([command]) => command)).toEqual(["change_apply", "exchange_export"]);
    expect(fake.project).toEqual(expected);
    expect(fake.snapshot().undo).toEqual({ label: "Choose parts for JLCPCB", actor: "user" });
    expect(title()).toBe("The files for JLCPCB are ready");
    expect(dialog().textContent).toContain("You buy and solder yourselfH1, R1, R3 and R4");
    await answer("Close");
    await act(() => backend.change.undo());
    expect(fake.project).toEqual(before);
  });

  it("T-BOARDUI-20 sends nothing when all is as before", async () => {
    const fake = await openList();
    click(PLUGS);
    click(PLUGS);
    await answer("Export…");
    expect([fake.count("change_apply"), fake.count("exchange_export")]).toEqual([0, 1]);
    expect(dialog().textContent).toContain("You buy and solder yourselfC24");
  });

  it.each([
    ["Cancel", () => answer("Cancel")],
    ["Escape", async () => void fireEvent(dialog(), new Event("cancel", { cancelable: true }))],
  ])("T-BOARDUI-20 changes nothing with %s", async (_, giveUp) => {
    const fake = await openList();
    click(PLUGS);
    await giveUp();
    expect(question()).toBeNull();
    expect([fake.count("change_apply"), fake.count("exchange_export"), leftOut(fake)]).toEqual([0, 0, ["C24"]]);
  });

  it("T-BOARDUI-20 keeps what an agent changes of the same component at the same time", async () => {
    const fake = await openList();
    const goOn = holdBackChanges(fake);
    click(PLUGS);
    await answer("Export…");
    await change(fake, PARTS.j1, { value: "Front motors" });
    await goOn();
    expect(leftOut(fake)).toEqual(["C24"]);
    await goOn();
    const [plug] = fake.project.circuits[0]!.components.filter(({ id: of }) => of === PARTS.j1);
    expect([plug!.value, leftOut(fake)]).toEqual(["Front motors", ["C24", "J1", "J2"]]);
    expect(title()).toBe("The files for JLCPCB are ready");
  });

  it("T-BOARDUI-20 lets nobody tick anything that would be lost while the change waits", async () => {
    const fake = await openList();
    const goOn = holdBackChanges(fake);
    click(PLUGS);
    await answer("Export…");
    expect(boxes().map(({ disabled }) => disabled)).toEqual([true, true, true, true]);
    await goOn();
    expect(leftOut(fake)).toEqual(["C24", "J1", "J2"]);
  });

  it("T-BOARDUI-20 asks about errors that have turned up meanwhile, and then for the folder", async () => {
    const fake = await openList();
    await spoil(fake, BOARD, [TOUCHING]);
    click(PLUGS);
    await answer("Export…");
    expect(title()).toBe("This board has 1 error");
    await answer("Export anyway");
    expect([title(), leftOut(fake)]).toEqual(["The files for JLCPCB are ready", ["C24", "J1", "J2"]]);
  });

  it("T-BOARDUI-20 asks for no folder when the user gives up while the change still waits", async () => {
    const fake = await openList();
    const goOn = holdBackChanges(fake);
    click(PLUGS);
    await answer("Export…");
    await answer("Cancel");
    await goOn();
    expect([question(), fake.count("exchange_export"), leftOut(fake)]).toEqual([null, 0, ["C24", "J1", "J2"]]);
  });

  it("T-BOARDUI-20 stays open and says why when the choice is refused", async () => {
    const fake = await openList();
    fake.refuse("change_apply", { code: "BOARD_BUSY", message: "the router works on this board" });
    click(HOLE);
    await answer("Export…");
    expect(within(dialog()).getByRole("alert").textContent).toBe("The router works on this board.");
    expect([isTicked(box(HOLE)), fake.count("exchange_export")]).toEqual([false, 0]);
    fake.off("change_apply");
    await answer("Export…");
    expect([title(), leftOut(fake)]).toEqual(["The files for JLCPCB are ready", ["C24", "H1"]]);
  });

  it("T-BOARDUI-20 keeps the choice when no folder is chosen", async () => {
    const fake = await openList();
    fake.on("exchange_export", () => null);
    click(PLUGS);
    await answer("Export…");
    expect([question(), leftOut(fake)]).toEqual([null, ["C24", "J1", "J2"]]);
    await choose(EXPORT);
    expect([isTicked(box(PLUGS)), sum()]).toEqual([false, "JLCPCB solders 4 of 7 parts. You buy and solder C24, J1 and J2 yourself."]);
  });
});
