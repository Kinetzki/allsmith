import { act, fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { choose, onlyElectronics, start } from "../../test/support/app";
import { DELETE_BOARD, ON_BOARD, PLACE, withBoardInAssembly } from "../../test/support/boardInAssembly";
import { reasons } from "../../test/support/details";
import { BOARD, board, electronics, ITEMS } from "../../test/support/electronics";
import { FakeFlatRenderer } from "../../test/support/fakeFlatRenderer";
import { press, submit, turnTo } from "../../test/support/form";
import { lendSpaces, turn as turnTheBoard } from "../../test/support/inSpace";
import { changeAs, settle } from "../../test/support/open";
import { problem } from "../../test/support/problems";
import type { FakeBackend } from "../dev/fakeBackend";
import { id, IDS } from "../dev/sample";
import { isBoardInUse } from "../features/board";
import type { Project } from "../shared/contract";
import { createWasmFlatRenderer, createWasmRenderer } from "../shared/renderer/wasm";
import { selectComponent } from "../shared/state/selection";
import { openDocument } from "../shared/state/workspace";
import { reloadProject } from "./projects";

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

const turn = (look: "2D" | "3D", index = 0) => turnTheBoard(look, inPane(index));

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

async function openAgain(): Promise<void> {
  await choose("Close project");
  await settle();
  fireEvent.click(screen.getByText("Bracket", { selector: ".ap-recent-name" }));
  await settle();
  await open(BOARD);
}

/** Goes from this project straight to another one. It is a copy, so its board has the same ID. */
async function openCopy(fake: FakeBackend): Promise<void> {
  fake.on("project_open_folder", () => ({ folder: "C:\\projects\\Copy", recovery: "none", is_drive_fragile: false }));
  await choose("Open project…");
  await settle();
  await open(BOARD);
}

const WITHOUT_MEMORY: [string, (fake: FakeBackend) => Promise<void>][] = [
  ["the project was opened again", openAgain],
  ["another project was opened instead", openCopy],
];

/** The Boards tab of a project with a circuit and its board. Every view gets a renderer. */
async function startWithBoard(prepare: (project: Project) => void = onlyElectronics()) {
  const flat: FakeFlatRenderer[] = [];
  vi.mocked(createWasmFlatRenderer).mockImplementation(async () => flat[flat.push(new FakeFlatRenderer()) - 1]!);
  const inSpace = lendSpaces();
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

  it.each(WITHOUT_MEMORY)("T-BOARDUI-10 is back in 2D after %s", async (_, change) => {
    const { fake } = await startWithBoard();
    await turn("3D");
    await change(fake);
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

  it("takes its open setup along when it is deleted", async () => {
    const { fake } = await startWithBoard(withOtherBoard);
    await turn("3D");
    press("Board setup");
    await changeAs(fake, "agent", [DELETE_BOARD]);
    expect(pictures()).toEqual(["Board Rear board"]);
    expect([screen.queryByRole("dialog"), isBoardInUse()]).toEqual([null, false]);
  });

  it("takes a refusal along when another board is opened", async () => {
    const { fake } = await startWithBoard(withOtherBoard);
    await turn("3D");
    fireEvent.click(within(screen.getByRole("region", { name: /^Components/ })).getByRole("button", { name: "R1 10k" }));
    fake.refuse("change_apply", { code: "INVALID_ARGS", message: "Somebody else works on it." });
    await submit("Take off the board");
    expect(reasons()).toEqual(["Somebody else works on it."]);
    await open(OTHER);
    expect(reasons()).toEqual([]);
  });

  it("makes way for what is left when the board is deleted", async () => {
    const { fake } = await startWithBoard(withOtherBoard);
    await turn("3D");
    await changeAs(fake, "agent", [DELETE_BOARD]);
    expect(pictures()).toEqual(["Board Rear board"]);
    expect(screen.queryByRole("alert")).toBeNull();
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

describe("T-VIEW-28 a board that was turned in 3D", () => {
  const TURNED = new Float64Array([4, 5, 6]);

  /** Shows the board in 3D, turned and in perspective. */
  async function startTurned(prepare?: (project: Project) => void) {
    const started = await startWithBoard(prepare);
    await turn("3D");
    started.inSpace[0]!.standpoint = TURNED;
    press("Switch to perspective view");
    return started;
  }

  /** What the latest view was told about its camera, and what its button offers. */
  const seenFrom = (views: { last(name: string): unknown[] | undefined; count(name: string): number }[]) => {
    const view = views.at(-1)!;
    return [view.last("setCamera"), view.count("fit"), screen.queryByRole("button", { name: "Switch to orthographic view" }) !== null];
  };

  it("T-VIEW-28 is seen as before after 2D, and after another document", async () => {
    const { inSpace } = await startTurned(withOtherBoard);
    await turn("2D");
    await turn("3D");
    expect(seenFrom(inSpace)).toEqual([[TURNED], 0, true]);
    inSpace[1]!.standpoint = TURNED;
    await open(OTHER);
    await open(BOARD);
    expect([inSpace.length, ...seenFrom(inSpace)]).toEqual([3, [TURNED], 0, true]);
  });

  it("T-VIEW-28 is framed in a new pane", async () => {
    const { inSpace } = await startTurned();
    await turn("2D");
    await turn("3D");
    await submit(RIGHT);
    await settle();
    expect([inSpace.length, ...seenFrom(inSpace).slice(0, 2)]).toEqual([3, undefined, 1]);
  });

  it.each(WITHOUT_MEMORY)("T-VIEW-28 is framed after %s", async (_, change) => {
    const { fake, inSpace } = await startTurned();
    await change(fake);
    await turn("3D");
    expect([inSpace.length, ...seenFrom(inSpace)]).toEqual([2, undefined, 1, false]);
  });

  it("T-VIEW-28 is seen as before after the files of the project were read again", async () => {
    const { inSpace } = await startTurned();
    await act(reloadProject);
    await open(BOARD);
    expect([inSpace.length, ...seenFrom(inSpace)]).toEqual([2, [TURNED], 0, true]);
  });
});

describe("T-BOARDUI-16 the flat picture in several panes", () => {
  it("T-BOARDUI-16 comes back as it was left after another board, and is whole in a new pane", async () => {
    const { flat } = await startWithBoard(withOtherBoard);
    const first = flat.at(-1)!;
    fireEvent.wheel(pictureIn(0), { deltaY: -100 });
    first.position = (x, y) => new Float64Array([12 + (x - 0.5) * 0.2, 7 - (y - 0.5) * 0.2]);
    await open(OTHER);
    await open(BOARD);
    expect(flat.at(-1)?.calls.filter(({ name }) => name === "show").map(({ args }) => args[0])).toEqual([12, 12]);
    await submit(RIGHT);
    await settle();
    expect(flat.at(-1)?.count("show")).toBe(0);
  });
});

describe("T-BOARDUI-13 what leads from elsewhere to a place on the board", () => {
  it("T-BOARDUI-13 shows a problem in 2D, close up", async () => {
    const { fake, flat } = await startWithBoard();
    fake.problems.set(ITEMS.board, [problem({ items: [`track:${ITEMS.track}`], at: [11, 12], text: "the track is too thin" })]);
    await act(() => fake.emit({ type: "settled", revision: fake.revision, board: ITEMS.board }));
    await settle();
    await turn("3D");
    fireEvent.click(screen.getByRole("tab", { name: /^Problems/ }));
    await settle();
    fireEvent.click(screen.getByRole("button", { name: /the track is too thin/i }));
    await settle();
    await settle();
    expect([pictures(), said()]).toEqual([[FLAT], ["2D"]]);
    expect(flat.at(-1)?.last("show")).toEqual([11, 12, 5, true]);
  });

  it("T-BOARDUI-13 shows a component of an assembly on its board in 2D, although that was left in 3D", async () => {
    const { flat } = await startWithBoard(withBoardInAssembly);
    await turn("3D");
    act(() => openDocument({ type: "assembly", id: IDS.assembly }));
    await settle();
    act(() => selectComponent({ instance: PLACE, item: ON_BOARD.r1 }));
    await submit("Show on the board");
    await settle();
    expect([pictures(), said()]).toEqual([[FLAT], ["2D"]]);
    expect(flat.at(-1)?.last("show")?.slice(0, 2)).toEqual([10, 20]);
  });
});
