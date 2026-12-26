import { act, fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { callsOf, onlyElectronics, start } from "../../test/support/app";
import { board, ITEMS } from "../../test/support/electronics";
import type { FakeFlatRenderer } from "../../test/support/fakeFlatRenderer";
import { FakeRenderer } from "../../test/support/fakeRenderer";
import { drawAtOnce, fields, lendRenderer } from "../../test/support/flat";
import { fill, holdBackChanges, press, submit, turnTo } from "../../test/support/form";
import { changeAs, settle } from "../../test/support/open";
import { id, IDS } from "../dev/sample";
import { createWasmRenderer } from "../shared/renderer/wasm";
import { startTask, workspace } from "../shared/state/workspace";

const RIGHT = "Split the view to the right";
const DOWN = "Split the view downwards";
const R1 = `unit:${ITEMS.r1}:1`;

const panes = () => [...document.querySelectorAll<HTMLElement>(".ap-pane")];
/** In the order in which the window shows them, from left to right and from top to bottom. */
const names = () => [...document.querySelectorAll(".ap-pane-name")].map(subjectOf);
const activeName = () => subjectOf(document.querySelector(".ap-pane-name[aria-current=true]"));
const subjectOf = (header: Element | null) => header?.getAttribute("aria-label")?.replace("View of ", "");
const activeTab = () => document.querySelector(".pn-modes [aria-current=page]")?.textContent;
const picturesIn = () => panes().map((pane) => pane.querySelector("[role=application]")?.getAttribute("aria-label"));
const toolbar = (name: string) => screen.queryByRole("toolbar", { name });

const pictureOf = (index: number) => within(panes()[index]!).getByRole("application");

/** A click of the mouse in a pane, whose renderer finds `item` there. */
async function clickIn(index: number, renderer?: FakeFlatRenderer, item?: string): Promise<void> {
  if (renderer) renderer.under = item ? [item] : [];
  const picture = pictureOf(index);
  const at = { button: 0, clientX: 100, clientY: 100 };
  fireEvent.pointerDown(picture, at);
  fireEvent.mouseDown(picture, { ...at, detail: 1 });
  fireEvent.pointerUp(picture, at);
  fireEvent.click(picture, at);
  await settle();
}

/** Two flat views that write down what they are told, in the order in which they are opened. */
async function startWithTwoViews() {
  drawAtOnce();
  const [left, right] = [lendRenderer(), lendRenderer()];
  const fake = await start({ prepare: onlyElectronics() });
  await submit(RIGHT);
  return { fake, left, right };
}

const isPressed = (name: string) => screen.getByRole("button", { name }).getAttribute("aria-pressed");

describe("T-SHELL-12 several documents side by side", () => {
  it("shows a part, a drawing and an assembly at once, and everything around them follows the active one", async () => {
    await start();
    expect(names()).toEqual([]);
    await submit(RIGHT);
    await turnTo("Drawings");
    await submit(DOWN);
    await turnTo("Assemblies");
    const [part, drawing, assembly] = ["part Bracket plate", "drawing Bracket plate", names()[2]];
    expect(names()).toEqual([part, drawing, expect.stringMatching(/^assembly /)]);
    expect([activeName(), activeTab()]).toEqual([assembly, "Assemblies"]);
    expect(toolbar("Part features")).toBeNull();

    await clickIn(0);
    expect([activeName(), activeTab()]).toEqual([part, "Parts"]);
    expect(toolbar("Part features")).not.toBeNull();
    expect(names()).toEqual([part, drawing, assembly]);

    fireEvent.pointerDown(screen.getByRole("group", { name: /^Sheet of/ }), { button: 0 });
    await settle();
    expect([activeName(), activeTab()]).toEqual([drawing, "Drawings"]);

    press(`View of ${assembly}`);
    expect(activeTab()).toBe("Assemblies");
  });

  it("leaves the picture and the camera of a pane alone when others come and go", async () => {
    const [first, second] = [new FakeRenderer(), new FakeRenderer()];
    vi.mocked(createWasmRenderer).mockResolvedValueOnce(first).mockResolvedValueOnce(second);
    await start();
    const canvas = pictureOf(0);
    await submit(RIGHT);
    await submit(DOWN);
    fireEvent.click(screen.getAllByRole("button", { name: /^Close the view of/ })[1]!);
    await settle();
    expect([panes().length, pictureOf(0)]).toEqual([2, canvas]);
    expect(first.isFree).toBe(false);
  });

  it("follows a change in every pane", async () => {
    const { fake } = await startWithTwoViews();
    await turnTo("Boards");
    expect(picturesIn()).toEqual(["Page Main", "Board Blinker board"]);
    await changeAs(fake, "agent", [{ type: "rename_board", board: ITEMS.board, name: "Front board" }]);
    await clickIn(0);
    await changeAs(fake, "agent", [{ type: "rename_board", board: ITEMS.board, name: "Rear board" }]);
    expect(names()).toEqual(["circuit Blinker", "board Rear board"]);
    expect(picturesIn()).toEqual(["Page Main", "Board Rear board"]);
  });

  it("puts away the tool of the pane that is left, and the press that leaves it selects in the other one", async () => {
    const { left, right } = await startWithTwoViews();
    await turnTo("Boards");
    press("Track");
    expect(isPressed("Track")).toBe("true");
    await clickIn(0, left, R1);
    expect([activeTab(), fields()[0]]).toEqual(["Circuits", ["Reference", "R1"]]);
    expect(left.last("setHighlight")?.[1]).toContain(R1);
    await clickIn(1, right);
    expect([isPressed("Track"), isPressed("Select")]).toEqual(["false", "true"]);
    expect(left.last("setHighlight")?.[1]).toEqual([]);
  });

  it("keeps what is selected and in the hand while the camera of a watched pane is moved", async () => {
    const { left } = await startWithTwoViews();
    await turnTo("Boards");
    press("Track");
    const picture = pictureOf(0);
    fireEvent.wheel(picture, { deltaY: -100, clientX: 50, clientY: 50 });
    fireEvent.pointerDown(picture, { button: 1, clientX: 10, clientY: 10 });
    fireEvent.pointerMove(picture, { buttons: 4, clientX: 60, clientY: 40 });
    fireEvent.pointerUp(picture, { button: 1, clientX: 60, clientY: 40 });
    await settle();
    expect([left.count("zoom"), left.count("pan")]).toEqual([1, 1]);
    expect([activeTab(), isPressed("Track")]).toEqual(["Boards", "true"]);
  });

  it("sends what was typed in a field when the press goes to another pane", async () => {
    const { fake, left, right } = await startWithTwoViews();
    await turnTo("Boards");
    await clickIn(0, left, R1);
    screen.getByLabelText<HTMLInputElement>("Value").focus();
    fill("Value", "47k");
    await clickIn(1, right);
    const sent = callsOf(fake, "change_draft");
    expect(sent).toHaveLength(1);
    expect(JSON.stringify(sent)).toContain("47k");
  });

  it("shows two pages of one circuit, and a new pane starts like the one it was split from", async () => {
    await startWithTwoViews();
    expect(picturesIn()).toEqual(["Page Main", "Page Main"]);
    const tabIn = (index: number, name: string) =>
      within(within(panes()[index]!).getByRole("navigation", { name: "Pages" })).getByRole("button", { name });
    fireEvent.click(tabIn(1, "Power"));
    await settle();
    expect(picturesIn()).toEqual(["Page Main", "Page Power"]);
    await submit(DOWN);
    expect(picturesIn()).toEqual(["Page Main", "Page Power", "Page Power"]);
    // As the keyboard does it, without a press of the mouse before.
    fireEvent.click(tabIn(0, "Power"));
    await settle();
    fireEvent.click(tabIn(1, "Main"));
    await settle();
    expect(picturesIn()).toEqual(["Page Power", "Page Main", "Page Power"]);
  });

  it("goes on with an open sketch on the way back", async () => {
    await start();
    await submit(RIGHT);
    act(() => startTask({ type: "sketch", feature: IDS.outline }));
    await settle();
    expect(toolbar("Sketch")).not.toBeNull();
    await clickIn(0);
    expect(toolbar("Sketch")).toBeNull();
    await clickIn(1);
    expect(toolbar("Sketch")).not.toBeNull();
  });

  it("does not open a form again whose change was accepted after the user had gone to another pane", async () => {
    const fake = await start();
    await submit(RIGHT);
    act(() => startTask({ type: "edit_feature", feature: IDS.plate }));
    await settle();
    fill("Distance", "15");
    const answerNext = holdBackChanges(fake);
    press("Apply");
    await clickIn(0);
    await answerNext();
    await clickIn(1);
    expect(fake.applied).toHaveLength(1);
    expect(workspace.get().task).toEqual({ type: "none" });
  });

  it("drops the open sketch of a watched pane when an agent deletes it", async () => {
    const fake = await start();
    await submit(RIGHT);
    act(() => startTask({ type: "sketch", feature: IDS.outline }));
    await clickIn(0);
    await changeAs(fake, "agent", [{ type: "delete_part", part: workspace.get().document!.id }]);
    await clickIn(1);
    expect(workspace.get().task).toEqual({ type: "none" });
  });

  it("turns a watched pane to the next document of its kind when an agent deletes the shown one", async () => {
    const { fake } = await startWithTwoViews();
    const spare = board(id(570), "Spare board");
    await changeAs(fake, "agent", [{ type: "add_board", board: spare }]);
    await turnTo("Boards");
    await clickIn(0);
    await changeAs(fake, "agent", [{ type: "delete_board", board: ITEMS.board }]);
    expect(names()).toEqual(["circuit Blinker", "board Spare board"]);
    expect(activeName()).toBe("circuit Blinker");
    await changeAs(fake, "agent", [{ type: "delete_board", board: spare.id }]);
    expect(names()).toEqual(["circuit Blinker", "circuit Blinker"]);
  });

  it("opens at most four panes", async () => {
    await start();
    await submit(RIGHT);
    await submit(DOWN);
    await submit(DOWN);
    expect(panes()).toHaveLength(4);
    for (const name of [RIGHT, DOWN]) expect(screen.getByRole<HTMLButtonElement>("button", { name }).disabled).toBe(true);
  });

  it("gives the room of a closed pane to its neighbour, which goes on when the active one was closed", async () => {
    await start();
    await submit(RIGHT);
    await turnTo("Drawings");
    const [part, drawing] = names();
    press(`Close the view of ${drawing}`);
    await settle();
    expect([panes().length, activeTab(), names()]).toEqual([1, "Parts", []]);
    expect(panes()[0]!.style.width).toBe("100%");

    await submit(RIGHT);
    await turnTo("Drawings");
    fireEvent.pointerDown(screen.getByRole("button", { name: `Close the view of ${part}` }), { button: 0 });
    press(`Close the view of ${part}`);
    await settle();
    expect([panes().length, activeTab()]).toEqual([1, "Drawings"]);
  });

  it("moves a divider with the mouse and with the arrow keys", async () => {
    await start();
    await submit(RIGHT);
    const divider = screen.getByRole("separator");
    vi.spyOn(divider.parentElement!, "getBoundingClientRect").mockReturnValue(new DOMRect(200, 0, 1000, 500));
    const widths = () => panes().map(({ style }) => Math.round(parseFloat(style.width)));
    fireEvent.pointerMove(divider, { buttons: 0, clientX: 300 });
    expect(widths()).toEqual([50, 50]);
    fireEvent.pointerDown(divider, { button: 0 });
    fireEvent.pointerMove(divider, { buttons: 1, clientX: 500 });
    expect(widths()).toEqual([30, 70]);
    fireEvent.pointerMove(divider, { buttons: 1, clientX: 210 });
    expect(widths()).toEqual([15, 85]);
    fireEvent.keyDown(divider, { key: "ArrowRight" });
    expect(widths()).toEqual([20, 80]);
    fireEvent.keyDown(divider, { key: "ArrowDown" });
    expect([widths(), divider.getAttribute("aria-valuenow")]).toEqual([[20, 80], "20"]);
  });

  it("starts another project with one pane", async () => {
    const fake = await start();
    await submit(RIGHT);
    fake.info = { folder: "C:\\Projects\\Lamp", recovery: "none", is_drive_fragile: false };
    fake.on("project_open_folder", () => fake.info);
    fireEvent.keyDown(window, { key: "o", ctrlKey: true });
    await settle();
    await settle();
    expect(panes()).toHaveLength(1);
  });
});
