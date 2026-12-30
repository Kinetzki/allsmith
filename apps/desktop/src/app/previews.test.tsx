import { act, fireEvent, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { answer, callsOf, choose, dialog, start, text } from "../../test/support/app";
import { ON_BOARD, withBoard } from "../../test/support/boardInAssembly";
import { BOARD, board, component, ITEMS, loose, placement } from "../../test/support/electronics";
import type { FakeRenderer } from "../../test/support/fakeRenderer";
import { turnTo } from "../../test/support/form";
import { lendSpaces, litIn } from "../../test/support/inSpace";
import { changeAs, settle } from "../../test/support/open";
import { box, click } from "../../test/support/ticks";
import type { FakeBackend } from "../dev/fakeBackend";
import { id, IDS } from "../dev/sample";
import type { BoardOutline, Project, ShownModel } from "../shared/contract";
import { REST } from "./dialogs/usePointedLine";

const STL = "Export parts as STL files…";
const FOR_JLCPCB = "Export boards for JLCPCB…";
const FACTORY = "Export boards as factory files…";
const ONE_BOARD = "Export for JLCPCB…";

const NOSE: ShownModel = { type: "part", id: id(700) };
const LID = id(701);
const ESC: ShownModel = { type: "board", id: id(720) };
const POWER: ShownModel = { type: "board", id: id(721) };
const PLUGS = { j3: id(730), j4: id(731) };
const COILS = { l3: id(732), l4: id(733) };
const plate = (): BoardOutline => ({ type: "own", shapes: [{ type: "rectangle", from: [0, 0], to: [20, 20] }] });

/** Four parts, of which the last one is only begun, and three boards with several components of a kind. */
function fill(project: Project): void {
  withBoard(project);
  const [bracket] = project.parts;
  project.parts.push({ ...structuredClone(bracket!), id: NOSE.id, name: "Nose" }, { id: LID, name: "Lid", features: [] });
  const [main] = project.boards;
  main!.name = "Main";
  const coils = [component(COILS.l3, "L3", { value: "10u" }), component(COILS.l4, "L4", { value: "10u" })];
  project.circuits[0]!.components.push(...coils);
  main!.placements.push(...coils.map((coil, index) => placement(coil.id, 10 + 10 * index, 40)));
  const plugs = [loose(PLUGS.j3, "J3", { value: "Motor" }), loose(PLUGS.j4, "J4", { value: "Motor" })];
  project.boards.push(board(ESC.id, "ESC", { outline: plate(), loose: plugs }), board(POWER.id, "Power", { outline: plate() }));
}

async function openList(entry: string, prepare: (project: Project) => void = () => undefined) {
  const spaces = lendSpaces();
  const fake = await start({
    prepare: (project) => {
      fill(project);
      prepare(project);
    },
  });
  if (entry === ONE_BOARD) await turnTo("Boards");
  await choose(entry);
  await settle();
  return { fake, spaces, preview: () => spaces.at(-1)! };
}

const line = (name: string) => within(within(dialog()).getByRole("list")).getByText(name).closest("li")!;
const picture = () => within(dialog()).getByRole("application");
/** By this event React knows both what the pointer leaves and what it comes to. */
const pass = (from: Element, to: Element) => fireEvent.pointerOut(from, { relatedTarget: to });
const enter = (name: string, from: Element = dialog()) => pass(from, line(name));
const leave = (name: string) => pass(line(name), dialog());
const move = (name: string) => fireEvent.pointerMove(line(name));
const wait = (time: number) => act(() => new Promise((resolve) => setTimeout(resolve, time)));

async function rest(): Promise<void> {
  await wait(REST + 20);
  await settle();
}

async function pointAt(name: string): Promise<void> {
  enter(name);
  move(name);
  await rest();
}

const focus = (name: string) => act(() => within(line(name)).getByRole("checkbox").focus());
const press = (key: string) => fireEvent.keyDown(document.activeElement!, { key });

async function reach(name: string): Promise<void> {
  focus(name);
  await rest();
}

const nameOf = (control: Element) => {
  const said = control.closest("label") ?? control;
  return control.getAttribute("aria-label") ?? said.querySelector("span")?.textContent ?? said.textContent;
};
const focused = () => nameOf(document.activeElement!);
/** Where the Tab key stops, from first to last. */
const stops = () =>
  [...dialog().querySelectorAll<HTMLElement>("*")]
    .filter((one) => one.tabIndex === 0 && !one.matches(":disabled"))
    .map(nameOf);

const asked = (fake: FakeBackend) => callsOf(fake, "scene_changes").map(([, args]) => (args as { model: ShownModel }).model);
const caption = () => dialog().querySelector("figcaption")?.textContent;
const marked = () => [...dialog().querySelectorAll("li[aria-current=true]")].map((one) => one.querySelector("span")?.textContent);
const shows = (fake: FakeBackend) => [asked(fake).at(-1), caption(), marked()];
const frames = (renderer: FakeRenderer) => renderer.count("fit");

const BRACKET: ShownModel = { type: "part", id: IDS.bracket };
const PIN: ShownModel = { type: "part", id: IDS.pin };

type Line = [model: ShownModel, name: string];
const LISTS: [entry: string, lines: [Line, Line, Line]][] = [
  [STL, [[BRACKET, "Bracket plate"], [PIN, "Pin block"], [NOSE, "Nose"]]],
  [FOR_JLCPCB, [[BOARD, "Main"], [ESC, "ESC"], [POWER, "Power"]]],
  [FACTORY, [[BOARD, "Main"], [ESC, "ESC"], [POWER, "Power"]]],
];

describe("T-PANEL-47 the preview beside the lists of what is exported", () => {
  it.each(LISTS)("T-PANEL-47 shows the first ticked one at first: %s", async (entry, [, [second, name]]) => {
    const { fake } = await openList(entry, (project) => {
      project.parts[0]!.left_out_of_export = true;
      project.boards[0]!.left_out_of_export = true;
    });
    expect(shows(fake)).toEqual([second, name, [name]]);
  });

  it.each(LISTS)("T-PANEL-47 shows the one that the pointer rests on, and keeps it: %s", async (entry, [[first, name], , [third, last]]) => {
    const { fake, preview } = await openList(entry);
    expect(shows(fake)).toEqual([first, name, [name]]);
    await pointAt(last);
    expect(shows(fake)).toEqual([third, last, [last]]);
    expect(frames(preview())).toBe(2);
    leave(last);
    await rest();
    expect(shows(fake)).toEqual([third, last, [last]]);
  });

  it("T-PANEL-47 shows the first one that can be ticked when none is", async () => {
    const { fake } = await openList(STL, (project) => {
      project.parts[0]!.features = [];
      for (const part of project.parts) part.left_out_of_export = true;
    });
    expect(shows(fake)).toEqual([PIN, "Pin block", ["Pin block"]]);
  });

  it("T-PANEL-47 passes over the lines that the pointer only crosses", async () => {
    const { fake } = await openList(STL);
    const before = asked(fake).length;
    for (const name of ["Pin block", "Nose"]) {
      enter(name);
      move(name);
      await wait(REST / 3);
      leave(name);
    }
    await rest();
    expect(asked(fake)).toHaveLength(before);
    expect(caption()).toBe("Bracket plate");
  });

  it("T-PANEL-47 keeps the model when a drag that turns it ends on a line", async () => {
    await openList(STL);
    // Until the button is up, the pointer belongs to the picture, wherever it is.
    enter("Nose", picture());
    move("Nose");
    move("Nose");
    await rest();
    expect([caption(), marked()]).toEqual(["Bracket plate", ["Bracket plate"]]);
    leave("Nose");
    enter("Nose", picture().querySelector("canvas")!);
    move("Nose");
    await rest();
    expect([caption(), marked()]).toEqual(["Nose", ["Nose"]]);
  });

  it("T-PANEL-47 passes over a line that comes to the pointer, until the pointer moves there", async () => {
    await openList(STL);
    enter("Nose");
    await rest();
    expect(caption()).toBe("Bracket plate");
    move("Nose");
    await rest();
    expect(caption()).toBe("Nose");
  });

  it.each(LISTS)("T-PANEL-47 shows the one that the arrow keys lead to, and none on the way: %s", async (entry, lines) => {
    const { fake } = await openList(entry);
    const [, [second], [third, last]] = lines;
    act(() => within(dialog()).getAllByRole("checkbox")[0]!.focus());
    for (const [, name] of lines) {
      press("ArrowDown");
      expect(focused()).toBe(name);
    }
    press("ArrowDown");
    expect(focused(), "nothing can be ticked below it").toBe(last);
    await rest();
    expect(shows(fake)).toEqual([third, last, [last]]);
    expect(asked(fake)).not.toContainEqual(second);
    press("ArrowUp");
    expect(focused()).toBe(lines[1][1]);
  });

  it.each(LISTS)("T-PANEL-47 comes with Tab from the marked line to its model: %s", async (entry, [[, first], [, second]]) => {
    await openList(entry);
    const parts = (name: string) => (entry === FOR_JLCPCB ? [`Parts of ${name}…`] : []);
    const all = entry === STL ? "All parts" : "All boards";
    for (const name of [first, second]) {
      await pointAt(name);
      expect(stops()).toEqual([all, name, ...parts(name), `3D preview of ${name}`, "Cancel", "Export…"]);
    }
  });

  it("T-PANEL-47 goes on to the next line from the button in a line, too", async () => {
    await openList(FOR_JLCPCB);
    act(() => within(line("Main")).getByRole("button").focus());
    press("ArrowDown");
    expect(focused()).toBe("ESC");
  });

  it("T-PANEL-47 shows the line of the keyboard although the list scrolls away under the pointer", async () => {
    await openList(STL);
    await pointAt("Nose");
    focus("Pin block");
    leave("Nose");
    enter("Lid");
    await rest();
    expect(caption()).toBe("Pin block");
  });

  it("T-PANEL-47 stays with it when the focus only comes back with the window", async () => {
    await openList(STL);
    await reach("Pin block");
    await pointAt("Nose");
    fireEvent.focus(box("Pin block"));
    await rest();
    expect(caption()).toBe("Nose");
  });

  it("T-PANEL-47 stays with it when ticks change", async () => {
    const { fake } = await openList(STL);
    await click("All parts");
    expect(shows(fake)).toEqual([BRACKET, "Bracket plate", ["Bracket plate"]]);
    await pointAt("Nose");
    await click("All parts");
    expect(shows(fake)).toEqual([NOSE, "Nose", ["Nose"]]);
  });

  it("T-PANEL-47 says why a part that cannot be ticked is not to be seen", async () => {
    await openList(STL);
    await pointAt("Lid");
    expect(box("Lid no body yet").disabled).toBe(true);
    expect(within(dialog()).getByText("The part has no body yet.")).toBeDefined();
    expect([caption(), marked()]).toEqual(["Lid", ["Lid"]]);
  });

  it("T-PANEL-47 goes back to the first one when an agent deletes the one that is shown", async () => {
    const { fake } = await openList(STL);
    await pointAt("Nose");
    await changeAs(fake, "agent", [{ type: "delete_part", part: NOSE.id }]);
    expect(shows(fake)).toEqual([BRACKET, "Bracket plate", ["Bracket plate"]]);
  });

  it("T-PANEL-47 says so when the graphics cannot draw, and the export works all the same", async () => {
    const fake = await start({ prepare: fill });
    await choose(STL);
    await settle();
    const said = within(dialog()).getByRole("alert").textContent;
    expect(said).toContain("The preview is not available");
    expect(said).toContain("The export works without it.");
    await pointAt("Nose");
    expect([caption(), marked()]).toEqual(["Nose", ["Nose"]]);
    await answer("Export…");
    expect(callsOf(fake, "exchange_export_all")).toHaveLength(1);
    expect(text("status")).toContain("Exported 3 STL files");
  });

  it("T-PANEL-47 gives its renderer back with the window", async () => {
    const { preview } = await openList(STL);
    const renderer = preview();
    expect(renderer.isFree).toBe(false);
    await answer("Cancel");
    expect(renderer.isFree).toBe(true);
  });
});

const bodies = (...components: string[]) => components.map((one) => `component:${one}:0`);

describe("T-PANEL-48 the preview beside the parts that JLCPCB solders", () => {
  it("T-PANEL-48 shows the board, and lights up nothing before a line is pointed at", async () => {
    const { fake, preview } = await openList(ONE_BOARD);
    expect([asked(fake).at(-1), caption(), marked()]).toEqual([BOARD, "Main", []]);
    expect(litIn(preview())).toEqual([]);
    const [first] = within(dialog()).getAllByRole("checkbox");
    expect(stops()).toEqual([nameOf(first!), "3D preview of Main", "Cancel", "Export…"]);
  });

  it.each([
    ["the pointer rests on", pointAt],
    ["the keyboard reaches", reach],
  ])("T-PANEL-48 lights up all components of the line that %s", async (_, go) => {
    const { fake, preview } = await openList(ONE_BOARD);
    const before = asked(fake).length;
    await go("L3 and L4");
    expect(litIn(preview())).toEqual(bodies(COILS.l3, COILS.l4));
    await go("J1");
    expect(litIn(preview())).toEqual([`${ON_BOARD.j1}:0`]);
    expect(dialog().querySelectorAll("li[aria-current=true]")).toHaveLength(1);
    expect(asked(fake)).toHaveLength(before);
  });

  it("T-PANEL-48 goes from line to line with the arrow keys", async () => {
    const { preview } = await openList(ONE_BOARD);
    const ticks = within(dialog()).getAllByRole("checkbox");
    act(() => ticks[0]!.focus());
    for (const tick of ticks.slice(1)) {
      press("ArrowDown");
      expect(document.activeElement).toBe(tick);
    }
    await rest();
    expect(litIn(preview())).not.toEqual([]);
    expect(stops()[0]).toBe(nameOf(ticks.at(-1)!));
  });

  it("T-PANEL-48 also shows and lights up what JLCPCB does not solder", async () => {
    const { preview } = await openList(ONE_BOARD, (project) => {
      for (const one of project.circuits[0]!.components) one.presence = { ...one.presence, in_placement: false };
    });
    await pointAt("L3 and L4");
    expect(within(line("L3 and L4")).getByRole<HTMLInputElement>("checkbox").checked).toBe(false);
    expect(litIn(preview())).toEqual(bodies(COILS.l3, COILS.l4));
  });

  it("T-PANEL-48 shows the board whose parts are opened from the list of the boards", async () => {
    const { fake, spaces, preview } = await openList(FOR_JLCPCB);
    const before = spaces.length;
    await answer("Parts of ESC…");
    await settle();
    expect(spaces).toHaveLength(before + 1);
    expect([asked(fake).at(-1), caption()]).toEqual([ESC, "ESC"]);
    await pointAt("J3 and J4");
    expect(litIn(preview())).toEqual([`loose:${PLUGS.j3}:0`, `loose:${PLUGS.j4}:0`]);
    await answer("Cancel");
    expect(preview().isFree).toBe(true);
    expect(spaces.at(-2)!.isFree).toBe(false);
  });

  it("T-PANEL-48 goes away with its board", async () => {
    const { fake, preview } = await openList(ONE_BOARD);
    const renderer = preview();
    await changeAs(fake, "agent", [{ type: "delete_board", board: ITEMS.board }]);
    expect(caption()).toBeUndefined();
    expect(renderer.isFree).toBe(true);
    expect(within(dialog()).getAllByRole("alert")).toHaveLength(1);
  });

  it("T-PANEL-48 follows an agent that makes one of them something else", async () => {
    const { fake, preview } = await openList(ONE_BOARD);
    await pointAt("L3 and L4");
    const coil = fake.project.circuits[0]!.components.find((one) => one.id === COILS.l4)!;
    const { reference, footprint, fitted, presence, fields } = coil;
    const details = { reference, value: "47u", footprint, fitted, presence, fields };
    await changeAs(fake, "agent", [
      { type: "edit_circuit", circuit: ITEMS.circuit, edits: [{ type: "set_details", component: COILS.l4, details }] },
    ]);
    expect(litIn(preview())).toEqual(bodies(COILS.l3));
  });
});
