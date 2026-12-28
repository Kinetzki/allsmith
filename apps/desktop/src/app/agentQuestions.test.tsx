import { emit } from "@tauri-apps/api/event";
import { act, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { answer, callsOf, choose, start, startWithFlatView } from "../../test/support/app";
import { AT_R1, layOut, R1, shownView } from "../../test/support/boardPage";
import { BOARD, CIRCUIT, electronics, ITEMS } from "../../test/support/electronics";
import { lendRenderer } from "../../test/support/flat";
import { press, submit, turnTo } from "../../test/support/form";
import { lendSpaces, litIn } from "../../test/support/inSpace";
import { changeAs, settle } from "../../test/support/open";
import type { FakeBackend } from "../dev/fakeBackend";
import { id, IDS } from "../dev/sample";
import type { AgentQuestion, Project, ToShow, WindowAnswer, WindowState } from "../shared/contract";
import { itemSelection, showItems } from "../shared/state/itemSelection";
import { selection } from "../shared/state/selection";
import { startTask, type Task, workspace } from "../shared/state/workspace";

const PART = { type: "part", id: IDS.bracket } as const;
const PIN = { type: "part", id: IDS.pin } as const;
const NUMBER = 7;

const withElectronics = (project: Project) => {
  Object.assign(project, electronics());
  layOut(project);
};

const answers = (fake: FakeBackend) =>
  callsOf(fake, "agent_answer").map(([, args]) => args as { number: number; answer: WindowAnswer });

async function ask(fake: FakeBackend, question: AgentQuestion["question"]): Promise<WindowAnswer> {
  const before = answers(fake).length;
  await emit("agent-asks", { number: NUMBER, question });
  await settle();
  const [given, ...more] = answers(fake).slice(before);
  if (!given || more.length > 0) throw new Error("The window has to answer once.");
  expect(given.number).toBe(NUMBER);
  return given.answer;
}

async function stateOf(fake: FakeBackend): Promise<WindowState> {
  const given = await ask(fake, { type: "state" });
  if (given.type !== "state") throw new Error(`The window answered ${given.type}.`);
  return given.state;
}

const wanted = (fake: FakeBackend, document: ToShow["document"], content: Partial<ToShow> = {}): ToShow => ({
  revision: fake.revision,
  document,
  page: null,
  view: null,
  feature: null,
  items: [],
  layer: null,
  place: null,
  ...content,
});

const show = (fake: FakeBackend, ...what: [ToShow["document"], Partial<ToShow>?]) =>
  ask(fake, { type: "show", wanted: wanted(fake, ...what) });

describe("T-PANEL-21 an agent asks what is open", () => {
  it("T-PANEL-21 names the documents of all panes, the active one first, and what is selected", async () => {
    const fake = await start({ prepare: withElectronics });
    await submit("Split the view to the right");
    await turnTo("Circuits");
    act(() => showItems([`unit:${ITEMS.r1}:1`], "everything"));
    expect(await stateOf(fake)).toEqual({
      panes: [
        { document: CIRCUIT, page: ITEMS.mainPage, view: null },
        { document: PART, page: null, view: null },
      ],
      selected: { items: [`unit:${ITEMS.r1}:1`], feature: null, shapes: [], component: null },
      busy_with: null,
      settings_open: false,
    });
  });

  it("T-PANEL-21 has nothing to name without a project", async () => {
    const fake = await start({ isOpen: false });
    expect(await stateOf(fake)).toMatchObject({ panes: [{ document: null, page: null }], busy_with: null });
  });

  it("T-PANEL-21 names the step of a part that is selected", async () => {
    const fake = await start();
    act(() => selection.set({ feature: IDS.plate }));
    expect((await stateOf(fake)).selected).toEqual({ items: [], feature: IDS.plate, shapes: [], component: null });
  });
});

describe("T-PANEL-21 an agent shows something", () => {
  it.each([
    ["an assembly", { type: "assembly", id: IDS.assembly }],
    ["a drawing", { type: "drawing", id: IDS.drawing }],
    ["a circuit", CIRCUIT],
    ["a board", BOARD],
    ["a symbol", { type: "symbol", id: ITEMS.resistorSymbol }],
    ["a footprint", { type: "footprint", id: ITEMS.resistorFootprint }],
  ] as const)("T-PANEL-21 opens %s", async (_, document) => {
    const fake = await start({ prepare: withElectronics });
    expect(await show(fake, document)).toEqual({ type: "shown" });
    expect(workspace.get().document).toEqual(document);
  });

  it("T-PANEL-21 opens a part and selects its step", async () => {
    const fake = await start();
    expect(await show(fake, PIN, { feature: IDS.pinBody })).toEqual({ type: "shown" });
    expect(workspace.get().document).toEqual(PIN);
    expect(selection.get().feature).toBe(IDS.pinBody);
  });

  it("T-PANEL-21 brings a component of a board into view, and its layer to the top", async () => {
    const { fake, renderer } = await startWithFlatView(withElectronics);
    const place = { at: [...AT_R1] as [number, number], radius: 4, is_close: true };
    expect(await show(fake, BOARD, { items: [R1], layer: "B.Cu", place })).toEqual({ type: "shown" });
    await settle();
    expect(itemSelection.get().selected).toEqual([R1]);
    expect(renderer.last("show")).toEqual([...AT_R1, 4, true]);
    expect(shownView(fake)).toMatchObject({ top: "B.Cu", layers: expect.arrayContaining(["B.Cu"]) });
  });

  it("T-PANEL-21 turns to the page of a circuit", async () => {
    const fake = await start({ prepare: withElectronics });
    expect(await show(fake, CIRCUIT, { page: ITEMS.powerPage })).toEqual({ type: "shown" });
    expect((await stateOf(fake)).panes).toEqual([{ document: CIRCUIT, page: ITEMS.powerPage, view: null }]);
  });

  it("T-PANEL-21 leaves the selection alone when the document is open already and nothing in it was named", async () => {
    const fake = await start({ prepare: withElectronics });
    await show(fake, BOARD, { items: [R1], place: { at: [...AT_R1], radius: 4, is_close: true } });
    expect(await show(fake, BOARD)).toEqual({ type: "shown" });
    expect(itemSelection.get().selected).toEqual([R1]);
  });

  it("T-PANEL-21 says that a document is gone", async () => {
    const fake = await start();
    expect(await show(fake, { type: "part", id: ITEMS.missing })).toEqual({ type: "gone" });
    expect(workspace.get().document).toEqual(PART);
  });

  it("T-PANEL-21 waits until the window has heard of the change that made the document", async () => {
    const fake = await start();
    const made = { type: "part", id: id(77) } as const;
    const asked = wanted(fake, made, { revision: fake.revision + 1 });
    await emit("agent-asks", { number: NUMBER, question: { type: "show", wanted: asked } });
    await settle();
    expect(answers(fake)).toEqual([]);
    await changeAs(fake, "agent", [{ type: "add_part", id: made.id, name: "Lid" }]);
    expect(answers(fake)).toEqual([{ number: NUMBER, answer: { type: "shown" } }]);
    expect(workspace.get().document).toEqual(made);
  });
});

describe("T-SHELL-48 an agent shows a board in 3D", () => {
  const AT = { at: [...AT_R1] as [number, number], radius: 4, is_close: true };
  const pictures = () => screen.getAllByRole("application").map((picture) => picture.getAttribute("aria-label"));
  const views = async (fake: FakeBackend) => (await stateOf(fake)).panes.map(({ view }) => view);

  it("T-SHELL-48 selects a component there, says what is shown, and turns to its place in 2D", async () => {
    const spaces = lendSpaces();
    const { fake, renderer } = await startWithFlatView(withElectronics);
    expect(await show(fake, BOARD, { view: "3d", items: [R1] })).toEqual({ type: "shown" });
    await settle();
    expect(pictures()).toEqual(["3D view"]);
    expect(litIn(spaces.at(-1)!)).toEqual([`${R1}:0`]);
    expect(await stateOf(fake)).toMatchObject({ panes: [{ document: BOARD, view: "3d" }], selected: { items: [R1] } });

    expect(await show(fake, BOARD, { view: "2d", items: [R1], layer: "F.Cu", place: AT })).toEqual({ type: "shown" });
    await settle();
    expect(pictures()).toEqual(["Board Blinker board"]);
    expect(renderer.last("show")).toEqual([...AT_R1, 4, true]);
    expect(await views(fake)).toEqual(["2d"]);
  });

  it("T-SHELL-48 leaves the selection and the place in 2D alone when nothing was named", async () => {
    lendSpaces();
    const { fake } = await startWithFlatView(withElectronics);
    await show(fake, BOARD, { view: "2d", items: [R1], layer: "F.Cu", place: AT });
    await settle();
    await show(fake, BOARD, { view: "3d" });
    await settle();
    const flat = lendRenderer();
    await show(fake, BOARD, { view: "2d" });
    await settle();
    expect([pictures(), itemSelection.get().selected]).toEqual([["Board Blinker board"], [R1]]);
    expect(flat.count("update")).toBeGreaterThan(0);
    expect(flat.calls).not.toContainEqual({ name: "show", args: [...AT_R1, 4, true] });
  });

  it("T-SHELL-48 leaves the other pane as it is, and says of each what it shows", async () => {
    lendSpaces();
    const { fake } = await startWithFlatView(withElectronics);
    await show(fake, BOARD, { view: "2d" });
    await submit("Split the view to the right");
    await show(fake, BOARD, { view: "3d" });
    await settle();
    expect(pictures()).toEqual(["Board Blinker board", "3D view"]);
    expect(await views(fake)).toEqual(["3d", "2d"]);
    await show(fake, PIN);
    expect(await views(fake)).toEqual([null, "2d"]);
  });

  it("T-SHELL-48 does nothing while the user is busy", async () => {
    const { fake } = await startWithFlatView(withElectronics);
    await show(fake, BOARD, { view: "2d" });
    press("Track");
    await settle();
    expect(await show(fake, BOARD, { view: "3d", items: [R1] })).toMatchObject({ type: "busy" });
    expect([pictures(), await views(fake)]).toEqual([["Board Blinker board"], ["2d"]]);
  });
});

describe("T-PANEL-21 a user who is busy is left alone", () => {
  /** Shows nothing, and says to both questions what the user is doing. */
  async function expectBusy(fake: FakeBackend, busy: string): Promise<void> {
    const { document } = workspace.get();
    expect(await show(fake, PIN)).toEqual({ type: "busy", with: busy });
    expect(workspace.get().document).toEqual(document);
    expect((await stateOf(fake)).busy_with).toBe(busy);
  }

  it.each<[string, Task]>([
    ["a sketch", { type: "sketch", feature: IDS.outline }],
    ["a step of a part", { type: "edit_feature", feature: IDS.plate }],
    ["an instance in an assembly", { type: "insert_board" }],
  ])("T-PANEL-21 with %s", async (name, task) => {
    const fake = await start();
    act(() => startTask(task));
    await settle();
    await expectBusy(fake, name);
    expect(workspace.get().task).toEqual(task);
  });

  it("T-PANEL-21 with a track in the hand, but not after it was put down", async () => {
    const fake = await start({ prepare: withElectronics });
    await turnTo("Boards");
    press("Track");
    await settle();
    await expectBusy(fake, "a tool on a board, page or drawing");
    press("Select");
    await settle();
    expect(await show(fake, PIN)).toEqual({ type: "shown" });
  });

  it("T-PANEL-21 with an open question", async () => {
    const fake = await start({ isDirty: true });
    await choose("Close project");
    await expectBusy(fake, "a question or a dialog");
    await answer("Cancel");
    expect(await show(fake, PIN)).toEqual({ type: "shown" });
  });

  it("T-PANEL-21 with the settings, of which it says so", async () => {
    const fake = await start();
    await submit("Settings");
    await expectBusy(fake, "the settings");
    expect((await stateOf(fake)).settings_open).toBe(true);
  });
});
