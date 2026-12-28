import { act, fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { choose, onlyElectronics, start } from "../../test/support/app";
import { DELETE_BOARD, REMOVE_EDGE } from "../../test/support/boardInAssembly";
import { BOARD, board, electronics } from "../../test/support/electronics";
import { FakeFlatRenderer } from "../../test/support/fakeFlatRenderer";
import { FakeRenderer } from "../../test/support/fakeRenderer";
import { press, submit, turnTo } from "../../test/support/form";
import { changeAs, settle } from "../../test/support/open";
import { id } from "../dev/sample";
import type { Project } from "../shared/contract";
import { createWasmFlatRenderer, createWasmRenderer } from "../shared/renderer/wasm";
import { openDocument } from "../shared/state/workspace";

const RIGHT = "Split the view to the right";
const OTHER = { type: "board", id: id(590) } as const;
const FLAT = "Board Blinker board";
const IN_SPACE = "3D view";

const withOtherBoard = onlyElectronics({
  boards: [...electronics().boards, board(OTHER.id, "Rear board", { outline: electronics().boards[0]!.outline })],
});

const panes = () => [...document.querySelectorAll<HTMLElement>(".ap-pane")];
const inPane = (index: number) => within(panes()[index]!);
const pictureIn = (index: number) => inPane(index).getByRole("application");

/** What each pane shows. */
const pictures = () => panes().map((_, index) => pictureIn(index).getAttribute("aria-label"));

/** What the switch of each pane says it shows. */
const said = () =>
  panes().map((_, index) =>
    ["2D", "3D"].filter((name) => inPane(index).getByRole("button", { name }).getAttribute("aria-pressed") === "true").join(),
  );

async function turn(look: "2D" | "3D", index = 0): Promise<void> {
  fireEvent.click(inPane(index).getByRole("button", { name: look }));
  await settle();
  await settle();
}

async function strike(target: Element | Window = window, init: KeyboardEventInit = {}): Promise<void> {
  fireEvent.keyDown(target, { key: "3", altKey: true, ...init });
  await settle();
  await settle();
}

async function open(document: typeof BOARD | typeof OTHER): Promise<void> {
  act(() => openDocument(document));
  await settle();
  await settle();
}

/** The Boards tab of a project with a circuit and its board. Every view gets a renderer. */
async function startWithBoard(prepare: (project: Project) => void = onlyElectronics()) {
  const flat: FakeFlatRenderer[] = [];
  const inSpace: FakeRenderer[] = [];
  vi.mocked(createWasmFlatRenderer).mockImplementation(async () => flat[flat.push(new FakeFlatRenderer()) - 1]!);
  vi.mocked(createWasmRenderer).mockImplementation(async () => inSpace[inSpace.push(new FakeRenderer()) - 1]!);
  const fake = await start({ prepare });
  await turnTo("Boards");
  await settle();
  return { fake, flat, inSpace };
}

describe("T-BOARDUI-10 the switch between 2D and 3D", () => {
  it("T-BOARDUI-10 shows the board in 3D and flat again, and changes nothing in the project", async () => {
    const { fake, flat, inSpace } = await startWithBoard();
    expect([pictures(), said()]).toEqual([[FLAT], ["2D"]]);
    expect(inSpace).toHaveLength(0);

    await turn("3D");
    expect([pictures(), said()]).toEqual([[IN_SPACE], ["3D"]]);
    expect(fake.calls.findLast(({ command }) => command === "scene_changes")?.args.model).toEqual(BOARD);
    expect(inSpace[0]?.count("setScene")).toBe(1);
    expect(flat.every(({ isFree }) => isFree)).toBe(true);

    await turn("2D");
    expect([pictures(), said()]).toEqual([[FLAT], ["2D"]]);
    expect(inSpace[0]?.isFree).toBe(true);
    expect([fake.applied, fake.revision, fake.dirty]).toEqual([[], 1, false]);
  });

  it("T-BOARDUI-10 goes to and fro with Alt+3, and the picture that comes gets the keys", async () => {
    const { inSpace } = await startWithBoard();
    pictureIn(0).focus();
    await strike(pictureIn(0));
    expect(pictures()).toEqual([IN_SPACE]);
    expect(document.activeElement).toBe(pictureIn(0));
    fireEvent.keyDown(document.activeElement!, { key: "5" });
    expect(inSpace[0]?.last("setStandardView")).toEqual(["top"]);
    await strike(pictureIn(0));
    expect(pictures()).toEqual([FLAT]);
    expect(document.activeElement).toBe(pictureIn(0));
  });

  it("T-BOARDUI-10 leaves the focus where it is outside of the picture", async () => {
    await startWithBoard();
    const tab = screen.getByRole("button", { name: /^Boards/ });
    tab.focus();
    await strike(tab);
    expect([pictures(), document.activeElement]).toEqual([[IN_SPACE], tab]);
  });

  it("T-BOARDUI-10 stays as it is when the one that is on is pressed once more", async () => {
    const { inSpace } = await startWithBoard();
    await turn("3D");
    await turn("3D");
    expect([pictures(), inSpace.length]).toEqual([[IN_SPACE], 1]);
  });

  it("T-BOARDUI-10 switches only once while the keys are held down", async () => {
    await startWithBoard();
    await strike();
    await strike(window, { repeat: true });
    expect(pictures()).toEqual([IN_SPACE]);
  });

  it("T-BOARDUI-10 leaves a second pane with the same board alone", async () => {
    await startWithBoard();
    await submit(RIGHT);
    await turn("3D", 1);
    expect([pictures(), said()]).toEqual([
      [FLAT, IN_SPACE],
      ["2D", "3D"],
    ]);
    // The key is meant for the pane that the user works in.
    await strike();
    expect(pictures()).toEqual([FLAT, FLAT]);
    // As the keyboard does it, without a press of the mouse that makes the pane the active one.
    await turn("3D", 0);
    expect(pictures()).toEqual([IN_SPACE, FLAT]);
    await strike();
    expect(pictures()).toEqual([FLAT, FLAT]);
  });

  it("T-BOARDUI-10 starts a pane that is split off in the same way, and lets it go its own", async () => {
    await startWithBoard();
    await turn("3D");
    await submit(RIGHT);
    await settle();
    expect(pictures()).toEqual([IN_SPACE, IN_SPACE]);
    await turn("2D", 1);
    expect(pictures()).toEqual([IN_SPACE, FLAT]);
  });

  it("T-BOARDUI-10 opens every board in 2D, and comes back to each one as it was left", async () => {
    await startWithBoard(withOtherBoard);
    await turn("3D");
    await open(OTHER);
    expect(pictures()).toEqual(["Board Rear board"]);
    await open(BOARD);
    expect([pictures(), said()]).toEqual([[IN_SPACE], ["3D"]]);
    await turnTo("Circuits");
    await turnTo("Boards");
    await settle();
    expect(pictures()).toEqual([IN_SPACE]);
  });

  it("T-BOARDUI-10 is back in 2D after the project was opened again", async () => {
    await startWithBoard();
    await turn("3D");
    await choose("Close project");
    await settle();
    fireEvent.click(screen.getByText("Bracket", { selector: ".ap-recent-name" }));
    await settle();
    await settle();
    await open(BOARD);
    expect([pictures(), said()]).toEqual([[FLAT], ["2D"]]);
  });
});

describe("a board in 3D while something else happens", () => {
  it("puts away what was in the hand", async () => {
    await startWithBoard();
    press("Track");
    await turn("3D");
    await turn("2D");
    expect(screen.getByRole("button", { name: "Select" }).getAttribute("aria-pressed")).toBe("true");
  });

  it("can be set up there as well", async () => {
    await startWithBoard();
    await turn("3D");
    press("Board setup");
    expect(screen.getByRole("dialog")).toBeDefined();
    expect(pictures()).toEqual([IN_SPACE]);
  });

  it("makes way for what is left when the board is deleted", async () => {
    const { fake } = await startWithBoard(withOtherBoard);
    await turn("3D");
    await changeAs(fake, "agent", [DELETE_BOARD]);
    expect(pictures()).toEqual(["Board Rear board"]);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("says what is missing when there is nothing to see", async () => {
    const { fake } = await startWithBoard();
    await turn("3D");
    expect(screen.queryByText(/needs a closed edge/)).toBeNull();
    await changeAs(fake, "agent", [REMOVE_EDGE]);
    expect(screen.getByText("A board needs a closed edge to be seen in 3D.")).toBeDefined();
  });

  it("leads back when nothing can draw in 3D", async () => {
    await startWithBoard();
    vi.mocked(createWasmRenderer).mockRejectedValue(new Error("no adapter"));
    await turn("3D");
    expect(screen.getByRole("alert").textContent).toContain("The 3D view is not available");
    // The switch has to lie above the message, which covers the whole view.
    const message = screen.getByRole("alert").compareDocumentPosition(screen.getByRole("button", { name: "2D" }));
    expect(message & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    await turn("2D");
    expect(pictures()).toEqual([FLAT]);
  });
});
