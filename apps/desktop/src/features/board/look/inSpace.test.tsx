import { act, fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { AT_R1, HOLE, openBoard, R1, R10, sentBoardEdits, sentMoves, shownBoard, TRACK, withoutEdge } from "../../../../test/support/boardPage";
import { enter, noteAt, reasons } from "../../../../test/support/details";
import { ITEMS } from "../../../../test/support/electronics";
import { click as clickFlat, lendRenderer, picture } from "../../../../test/support/flat";
import { fill, holdBack, press, submit, tick } from "../../../../test/support/form";
import { backToFlat, lendSpaces, openInSpace, turn } from "../../../../test/support/inSpace";
import { changeAs, settle } from "../../../../test/support/open";
import { CHOOSE, shapes, shapesIn } from "../../../../test/support/ownShapes";
import type { FakeFlatRenderer } from "../../../../test/support/fakeFlatRenderer";
import type { Project } from "../../../shared/contract";
import { clearItems, itemSelection } from "../../../shared/state/itemSelection";
import { undo } from "../../../shared/state/session";
import { workspace } from "../../../shared/state/workspace";

const FLAT = "Board Blinker board";
const IN_SPACE = "3D view";
const RESTS = "Switch to 2D to draw";

const shown = () => picture().getAttribute("aria-label");
const selected = () => itemSelection.get().selected;
const bodyOf = (item: string) => `${item}:0`;
const toolbar = () => within(screen.getByRole("toolbar", { name: "Board" }));
const tool = (name: string) => toolbar().getByRole<HTMLButtonElement>("button", { name });
const region = (name: string) => screen.queryByRole("region", { name });
const line = () => screen.queryByRole("button", { name: "Show the list" })?.parentElement?.querySelector("p")?.textContent;

async function choose(name: string): Promise<void> {
  const list = within(screen.getByRole("region", { name: /^Components/ }));
  fireEvent.click(list.getByRole("button", { name }));
  await settle();
}

describe("T-VIEW-27 the selection in both views", () => {
  const litFlat = (renderer: FakeFlatRenderer) => renderer.last("setHighlight")?.[1];

  it.each([
    ["one component", [R1], [bodyOf(R1)]],
    ["several", [R1, HOLE], [bodyOf(R1), bodyOf(HOLE)]],
    ["a track, which nothing stands for in 3D", [TRACK], []],
    ["a component and one of its pads", [R1, `pad:${R1}:1`], [bodyOf(R1)]],
  ])("T-VIEW-27 keeps %s, and lights components in both", async (_, items, bodies) => {
    const { lit } = await openInSpace();
    await turn("2D");
    act(() => itemSelection.set({ selected: items, sought: null, origin: null }));
    const spaces = lendSpaces();
    await turn("3D");
    expect(selected()).toEqual(items);
    expect(lit()).toEqual([]);
    expect(spaces[0]?.last("setHighlight")?.[1]).toEqual(bodies.map((body) => ({ body, kind: "body", index: 0 })));
    const flat = await backToFlat();
    expect(selected()).toEqual(items);
    expect(litFlat(flat)).toEqual(expect.arrayContaining(items));
  });

  it("T-VIEW-27 lights in 3D what is chosen in the list, and the camera stays", async () => {
    const { space, lit } = await openInSpace();
    const fits = space.count("fit");
    await choose("R1 10k");
    expect([selected(), lit(), shown()]).toEqual([[R1], [bodyOf(R1)], IN_SPACE]);
    expect([space.count("fit"), space.count("lookAtPlane")]).toEqual([fits, 0]);
  });

  it("T-VIEW-27 has what was selected in 3D selected in 2D", async () => {
    const { click } = await openInSpace();
    await click(bodyOf(R1));
    const flat = await backToFlat();
    expect(selected()).toEqual([R1]);
    expect(litFlat(flat)).toContain(R1);
  });

  it("T-VIEW-27 lets go of whatever is deleted meanwhile, also of what 3D does not show", async () => {
    const { fake } = await openInSpace();
    act(() => itemSelection.set({ selected: [TRACK, R1], sought: null, origin: null }));
    await changeAs(fake, "agent", [
      { type: "edit_board", board: ITEMS.board, edits: [{ type: "delete", tracks: [ITEMS.track], vias: [], areas: [], texts: [], drawings: [], loose: [] }] },
    ]);
    expect(selected()).toEqual([R1]);
  });
});

describe("T-BOARDUI-11 tools that rest in 3D", () => {
  const DRAWING = ["Track", "Via", "Copper area", "Footprint", "Text", "Draw", "Measure"];
  const OTHERS = ["Move", "Turn", "Flip", "Lock", "Delete", "Arrange", "Suggest places (1)", "Route…"];

  it("T-BOARDUI-11 are grey, say why, and work again in 2D", async () => {
    await openInSpace();
    act(() => itemSelection.set({ selected: [R1], sought: null, origin: null }));
    const states = () => [...DRAWING, ...OTHERS].map((name) => [tool(name).disabled, tool(name).title === RESTS]);
    expect(states()).toEqual([...DRAWING, ...OTHERS].map(() => [true, true]));
    const choices = () => toolbar().getAllByRole<HTMLSelectElement>("combobox").map(({ disabled }) => disabled);
    expect(choices()).toEqual([true, true]);
    await backToFlat();
    expect(states()).toEqual([...DRAWING, ...OTHERS].map(() => [false, false]));
    expect(choices()).toEqual([false, false]);
  });

  it("T-BOARDUI-11 hear no key, and no key changes the board", async () => {
    const { fake, space } = await openInSpace();
    act(() => itemSelection.set({ selected: [R1], sought: null, origin: null }));
    for (const key of ["x", "v", "z", "a", "t", "m", "r", "l", "Delete", "ArrowLeft", "PageDown"]) {
      fireEvent.keyDown(picture(), { key });
      await settle();
    }
    expect([sentBoardEdits(fake), sentMoves(fake)]).toEqual([[], []]);
    expect(tool("Select").getAttribute("aria-pressed")).toBe("true");
    expect(screen.queryByRole("dialog")).toBeNull();
    const fits = space.count("fit");
    fireEvent.keyDown(picture(), { key: "f" });
    fireEvent.keyDown(picture(), { key: "5" });
    expect([space.count("fit"), space.last("setStandardView")]).toEqual([fits + 1, ["top"]]);
  });

  it.each(["Board setup", "Put into an assembly…"])("T-BOARDUI-11 do not include %s", async (name) => {
    await openInSpace();
    expect(tool(name).disabled).toBe(false);
    press(name);
    expect(screen.getByRole("dialog")).toBeDefined();
    expect(shown()).toBe(IN_SPACE);
  });

  it("T-BOARDUI-11 put away a track that was begun in 2D", async () => {
    lendSpaces();
    const { renderer } = await openBoard();
    press("Track");
    await clickFlat(renderer, R1);
    await turn("3D");
    expect(tool("Select").getAttribute("aria-pressed")).toBe("true");
    await turn("2D");
    expect(tool("Track").getAttribute("aria-pressed")).toBe("false");
  });
});

describe("T-BOARDUI-12 lists and details in 3D", () => {
  it("T-BOARDUI-12 takes what is typed about a component like in 2D", async () => {
    const { fake, lit } = await openInSpace();
    await choose("R1 10k");
    expect(lit()).toEqual([bodyOf(R1)]);
    await enter("X", "12");
    fill("Side", "Back");
    await settle();
    tick("Locked");
    await settle();
    const [placement] = shownBoard().placements;
    expect(placement).toMatchObject({ component: ITEMS.r1, at: [12, AT_R1[1]], side: "back", locked: true });
    expect(sentBoardEdits(fake).flat().map(({ type }) => type)).toEqual(["place", "place", "place"]);
    expect(shown()).toBe(IN_SPACE);
  });

  it("T-BOARDUI-12 shows at its field why a value was refused", async () => {
    const { fake } = await openInSpace();
    await choose("R1 10k");
    fake.refuse("change_apply", { code: "INVALID_ARGS", message: "that is too far away" });
    await enter("X", "12");
    expect(noteAt("X")).toContain("That is too far away.");
  });

  it("T-BOARDUI-12 says over the view why a component stays on the board", async () => {
    const { fake } = await openInSpace();
    await choose("R1 10k");
    fake.refuse("change_apply", { code: "INVALID_ARGS", message: "Somebody else works on it." });
    await submit("Take off the board");
    expect(reasons()).toEqual(["Somebody else works on it."]);
  });

  it("T-BOARDUI-12 has no list of layers, which would change nothing", async () => {
    await openInSpace();
    expect(region("Layers")).toBeNull();
    await turn("2D");
    expect(region("Layers")).not.toBeNull();
  });

  it("T-BOARDUI-12 shows how far the router is, and locks the details meanwhile", async () => {
    const { fake } = await openInSpace();
    await choose("R1 10k");
    fake.router.start("agent", ITEMS.board);
    act(() => fake.router.finishRound());
    await settle();
    await settle();
    expect(shown()).toBe(IN_SPACE);
    const router = within(screen.getByRole("region", { name: "Router" }));
    expect(screen.getByLabelText<HTMLInputElement>("X").closest("fieldset")?.disabled).toBe(true);
    fireEvent.click(router.getByRole("button", { name: /^Stop/ }));
    await settle();
    await settle();
    expect(fake.count("routing_stop")).toBe(1);
  });
});

describe("T-BOARDUI-13 what needs a place in the flat picture", () => {
  it("T-BOARDUI-13 leads there when the edge is to be drawn", async () => {
    await openInSpace();
    lendRenderer();
    press("Board setup");
    press("Draw the edge");
    await settle();
    await settle();
    expect(shown()).toBe(FLAT);
    expect(screen.getByText("Click the corners of the board, one after the other.")).toBeDefined();
  });

  it.each([
    ["the list", () => press("Place R10")],
    ["the details", () => press("Place on the board")],
  ])("T-BOARDUI-13 leads there with a component in the hand that %s takes up", async (_, take) => {
    const { fake } = await openInSpace();
    await choose("R10 1k");
    take();
    await settle();
    await settle();
    expect([shown(), selected()]).toEqual([FLAT, [R10]]);
    expect(fake.calls.findLast(({ command }) => command === "query_lifted")?.args.items).toEqual([R10]);
  });
});

const withModels = ({ footprints }: Project) => {
  for (const footprint of footprints) {
    footprint.models = [{ file: "shape.step", copy: null, offset: [0, 0, 0], rotation: [0, 0, 0], scale: [1, 1, 1] }];
  }
};

describe("T-BOARDUI-14 components without a 3D shape on a board in 3D", () => {
  it("T-BOARDUI-14 says above the view how many there are, and lists them in the place of the details", async () => {
    const { lit } = await openInSpace();
    expect(line()).toBe("2 components have no 3D shape.");
    press("Show the list");
    const list = within(region("Missing 3D shapes")!);
    fireEvent.click(list.getByRole("button", { name: "R1" }));
    await settle();
    expect([selected(), lit()]).toEqual([[R1], [bodyOf(R1)]]);
    expect(list.getByRole("button", { name: "R1" }).getAttribute("aria-current")).toBe("true");
    press("Close the list");
    expect(region("Selection")).not.toBeNull();
    press("Show the list");
    await backToFlat();
    expect([line(), region("Missing 3D shapes"), region("Selection")]).toEqual([undefined, null, expect.anything()]);
  });

  it("T-BOARDUI-14 says why a body is made up, and takes its height for all with this footprint", async () => {
    const { fake, click } = await openInSpace();
    await click(bodyOf(R1));
    const details = () => region("Selection")!;
    expect(details().textContent).toContain("allsmith has made up a simple body for it. Its footprint has no 3D shape.");
    expect(noteAt("Height")).toBe("For both with this footprint.");
    await enter("Height", "0.5");
    expect(fake.applied.map(({ commands }) => commands)).toEqual([
      [{ type: "edit_footprint", footprint: ITEMS.resistorFootprint, edits: [{ type: "set_height", height: 0.5 }] }],
    ]);
    await click(bodyOf(HOLE));
    expect(details().textContent).toContain("allsmith has made up a simple body for it.");
    await backToFlat();
    expect(details().textContent).not.toContain("allsmith has made up a simple body for it.");
    expect(screen.queryByLabelText("Height")).toBeNull();
  });

  it.each([
    ["something else is selected", async () => act(() => clearItems())],
    ["the board is turned to 2D", backToFlat],
  ])("T-BOARDUI-14 does not lose a refused height when %s right after", async (_, leave) => {
    const { click } = await openInSpace();
    await click(bodyOf(R1));
    fill("Height", "2000");
    fireEvent.blur(screen.getByLabelText("Height"));
    await leave();
    await settle();
    await settle();
    expect(reasons()).toEqual([expect.stringMatching(/^The height of .* stays as it was\. Must be from 0 to 1000 mm\.$/)]);
  });

  it("T-BOARDUI-14 tells of shapes that are still loading, until they are there", async () => {
    const spaces = lendSpaces();
    const { fake } = await openBoard(withModels);
    fake.loading.add(ITEMS.resistorFootprint);
    await turn("3D");
    expect(spaces).toHaveLength(1);
    expect(line()).toBe("The 3D shape of 1 component is still loading.");
    await choose("R1 10k");
    expect(region("Selection")?.textContent).toContain("Its 3D shape is still loading.");
    await act(() => fake.loadShapes());
    await settle();
    expect([line(), screen.queryByLabelText("Height")]).toEqual([undefined, null]);
    expect(region("Selection")?.textContent).not.toContain("made up");
  });

  it("T-BOARDUI-14 asks for nothing as long as the board is seen flat", async () => {
    lendSpaces();
    const { fake } = await openBoard();
    await choose("R1 10k");
    expect(fake.count("query_boxed_components")).toBe(0);
  });
});

describe("T-LIBRARYUI-07 a 3D shape from a file for a component without one", () => {
  const REACH = "For both with this footprint.";
  const note = () => document.getElementById(button().getAttribute("aria-describedby") ?? "")?.textContent;
  const button = () => screen.getByRole<HTMLButtonElement>("button", { name: CHOOSE });
  const isMadeUp = () => region("Selection")!.textContent.includes("allsmith has made up a simple body for it.");

  it("T-LIBRARYUI-07 is offered with the simple body, and goes to all with the footprint", async () => {
    const { fake, click } = await openInSpace();
    await click(bodyOf(R1));
    expect(note()).toBe(REACH);
    fake.shapes.file = "resistor.step";
    await submit(CHOOSE);
    await settle();
    expect(fake.project.footprints.find(({ id }) => id === ITEMS.resistorFootprint)?.models).toHaveLength(1);
    expect([line(), isMadeUp(), shapes()]).toEqual([
      "1 component has no 3D shape.",
      false,
      [["resistor.step", "From a file"]],
    ]);
    await act(() => undo());
    await settle();
    expect([line(), isMadeUp()]).toEqual(["2 components have no 3D shape.", true]);
  });

  it("T-LIBRARYUI-07 stands below those that are there, also while they are still loading", async () => {
    lendSpaces();
    const { fake } = await openBoard(withModels);
    fake.loading.add(ITEMS.resistorFootprint);
    await turn("3D");
    await choose("R1 10k");
    expect([isMadeUp(), shapes(), note()]).toEqual([true, [["shape.step", "KiCad's"]], `Adds another 3D shape. ${REACH}`]);
  });

  it("T-LIBRARYUI-07 does not lose a refusal when something else is selected right after", async () => {
    const { fake, click } = await openInSpace();
    await click(bodyOf(R1));
    const release = holdBack(fake, "exchange_add_shape", () => {
      throw { code: "IMPORT_FAILED", message: "the file a.step has no solid in it", details: null };
    });
    press(CHOOSE);
    await settle();
    act(() => clearItems());
    await release();
    const told = /^The 3D shapes of .* stay as they were\. The file a\.step has no solid in it\.$/;
    expect(reasons()).toEqual([expect.stringMatching(told)]);
    press("Dismiss");
    expect(reasons()).toEqual([]);
  });
});

describe("T-LIBRARYUI-08 the 3D shape of a component that is seen with it", () => {
  it("T-LIBRARYUI-08 is turned right there, for all with the footprint", async () => {
    const { fake, click } = await openInSpace(withModels);
    await click(bodyOf(R1));
    expect(region("Selection")!.textContent).not.toContain("made up");
    expect(shapes()).toEqual([["shape.step", "KiCad's"]]);
    await submit("Turn about X by 90°");
    await settle();
    const sent = fake.calls.filter(({ command }) => command === "exchange_turn_shape").map(({ args }) => args);
    expect(sent).toEqual([{ footprint: ITEMS.resistorFootprint, index: 0, about: "x" }]);
    expect(shapesIn(fake).map(({ rotation }) => rotation)).toEqual([[270, 0, 0]]);
  });

  it("T-LIBRARYUI-08 is not asked for when the component has no body at all", async () => {
    await openInSpace(({ footprints }: Project) => {
      for (const footprint of footprints) footprint.height = 0;
    });
    await choose("R1 10k");
    expect(screen.queryByRole("group", { name: "3D shape" })).toBeNull();
  });

  it("T-LIBRARYUI-08 does not lose a refusal when something else is selected right after", async () => {
    const { click } = await openInSpace(withModels);
    await click(bodyOf(R1));
    fill("Scale X", "0");
    fireEvent.blur(screen.getByLabelText("Scale X"));
    act(() => clearItems());
    await settle();
    await settle();
    expect(reasons()).toEqual([expect.stringMatching(/^The 3D shapes of .* stay as they were\. Must not be 0\.$/)]);
  });
});

describe("T-BOARDUI-26 how high a simple body is", () => {
  const LINE = "Its height is about 6\u00a0mm, usual for this kind.";
  const details = () => region("Selection")!.textContent;
  const field = () => screen.getByLabelText<HTMLInputElement>("Height");
  const openAsPlugs = () =>
    openInSpace(({ footprints }: Project) => {
      for (const footprint of footprints) footprint.source = `Connector_JST:${footprint.name}`;
    });

  it("T-BOARDUI-26 says the usual height of the kind, until somebody enters the real one", async () => {
    const { click } = await openAsPlugs();
    await click(bodyOf(R1));
    expect(details()).toContain(`allsmith has made up a simple body for it. Its footprint has no 3D shape. ${LINE}`);
    expect([field().value, field().placeholder]).toEqual(["", "Not known"]);
    await enter("Height", "8.5");
    await settle();
    expect(details()).toContain("allsmith has made up a simple body for it. Its footprint has no 3D shape.");
    expect(details()).not.toMatch(/about|usual/);
    expect(field().value).toBe("8.5");
  });

  it("T-BOARDUI-26 says it in the list as well, for each footprint", async () => {
    await openAsPlugs();
    press("Show the list");
    const lines = [...region("Missing 3D shapes")!.querySelectorAll("p")].map(({ textContent }) => textContent);
    expect(lines.filter((text) => text === LINE)).toHaveLength(2);
  });

  it("T-BOARDUI-26 calls no height usual when nothing is known about the kind", async () => {
    const { click } = await openInSpace();
    await click(bodyOf(R1));
    expect(details()).toContain("allsmith does not know how high this kind usually is.");
    expect(details()).not.toContain("about");
  });
});

describe("T-BOARDUI-16 the flat picture as it was left", () => {
  /** Lets the stand-in say that its middle shows this place, at this scale. Without a layout it is one pixel large. */
  const seeing = (renderer: FakeFlatRenderer, [x, y]: [number, number], perPixel: number) => {
    renderer.position = (left, top) => new Float64Array([x + (left - 0.5) * perPixel, y - (top - 0.5) * perPixel]);
  };

  it("T-BOARDUI-16 shows the same place equally large", async () => {
    lendSpaces();
    const { renderer } = await openBoard();
    fireEvent.wheel(picture(), { deltaY: -100 });
    seeing(renderer, [12, 7], 0.05);
    await turn("3D");
    const flat = await backToFlat();
    // One millimetre is 5 pixels for the new one, so it takes a second word to show it four times as large.
    const shows = flat.calls.filter(({ name }) => name === "show").map(({ args }) => args);
    expect(shows).toEqual([
      [12, 7, 100, true],
      [12, 7, 25, true],
    ]);
    expect(flat.count("fit")).toBe(0);
  });

  it("T-BOARDUI-16 shows all of the board when nobody has looked closer", async () => {
    await openInSpace();
    const flat = await backToFlat();
    expect(flat.count("show")).toBe(0);
  });

  it.each([
    ["with the switch", () => press("2D")],
    [
      "to draw the edge",
      () => {
        press("Board setup");
        press("Draw the edge");
      },
    ],
  ])("T-BOARDUI-16 does not turn to what was chosen from the list in 3D, %s", async (_, goBack) => {
    await openInSpace();
    await choose("R1 10k");
    const flat = lendRenderer();
    goBack();
    await settle();
    await settle();
    expect([shown(), flat.count("show"), selected()]).toEqual([FLAT, 0, [R1]]);
  });
});

describe("T-VIEW-29 a board without an edge in 3D", () => {
  it("T-VIEW-29 leads to where the edge is set, like the flat picture", async () => {
    await openInSpace(withoutEdge);
    const view = within(screen.getByRole("application", { name: IN_SPACE }));
    expect(view.getByText(/This board has no edge yet\./)).toBeDefined();
    await submit("Set the edge…");
    expect(screen.getByRole("dialog")).toBeDefined();
    expect(workspace.get().document?.id).toBe(ITEMS.board);
  });
});
