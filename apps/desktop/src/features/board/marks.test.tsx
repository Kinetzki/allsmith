import { act, fireEvent, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { copper, openBoard, R10, sentBoardEdits, sentBoardLabels, shownBoard, strokes } from "../../../test/support/boardPage";
import { openTool, shownWords } from "../../../test/support/circuitPage";
import { fill, holdBackChanges, submit } from "../../../test/support/form";
import { isLibraryOpen, takeFromLibrary } from "../../../test/support/library";
import { key } from "../../../test/support/mouse";
import { settle } from "../../../test/support/open";
import { itemSelection } from "../../shared/state/itemSelection";
import { session } from "../../shared/state/session";
import { bringToTop } from "./layers/choice";

const hint = () => document.querySelector(".fl-hint")?.textContent;
const note = () => screen.queryByRole("alert")?.textContent;
const bring = async (layer: string) => {
  act(() => bringToTop(shownBoard().id, layer));
  await settle();
};
const drawn = (content: object) => [{ type: "draw", areas: [], texts: [], drawings: [], loose: [], ...content }];
const id = expect.any(String);

/** Where it comes in the stand-in's library, counted from its first footprint. */
const MOUNTING_HOLE = 5;
const HOLE_NAME = "MountingHole:MountingHole_3.2mm_M3";

describe("placing footprints that belong to no component", () => {
  const openLibrary = async () => {
    const opened = await openBoard();
    await key("a");
    return opened;
  };
  const loose = (content: object) =>
    drawn({ loose: [expect.objectContaining({ reference: "", locked: false, fitted: true, pads: {}, ...content })] });

  it("takes one from the library, and copies it into the project with the first one", async () => {
    const { fake, renderer, mouse } = await openLibrary();
    expect([isLibraryOpen(), openTool()]).toEqual([true, ["Footprint"]]);
    await takeFromLibrary(MOUNTING_HOLE);
    expect(isLibraryOpen()).toBe(false);
    mouse.move([5.04, 24.96]);
    await settle();
    expect(renderer.last("placePreview")).toEqual([5, 25, 0, false, 0, 0]);
    expect(hint()).toBe("Click where MountingHole_3.2mm_M3 goes. R turns it, F puts it on the back.");
    await mouse.click([5.04, 24.96]);
    await settle();
    await mouse.click([45, 25]);
    await settle();
    const copy = session.get().snapshot?.project.footprints.find(({ source }) => source === HOLE_NAME);
    expect(copy?.id).toMatch(/^[0-9a-f-]{36}$/);
    expect(fake.applied.map(({ commands }) => commands.map(({ type }) => type))).toEqual([
      ["add_footprint", "edit_board"],
      ["edit_board"],
    ]);
    expect(sentBoardEdits(fake)).toEqual([
      loose({ footprint: copy?.id, at: [5, 25], angle: 0, side: "front" }),
      loose({ footprint: copy?.id, at: [45, 25] }),
    ]);
    expect(sentBoardLabels(fake)).toEqual(["Place footprint", "Place footprint"]);
    expect(openTool()).toEqual(["Footprint"]);
  });

  it("turns it, puts it on the back, and does not put a second copy of it into the project", async () => {
    const { fake, mouse } = await openLibrary();
    await takeFromLibrary(MOUNTING_HOLE);
    await key("r");
    await key("f");
    expect(hint()).toMatch(/F puts it on the front\.$/);
    const answer = holdBackChanges(fake);
    await mouse.click([10, 10]);
    await mouse.click([20, 10]);
    await answer();
    await settle();
    expect(sentBoardEdits(fake)).toEqual([loose({ at: [10, 10], angle: 90, side: "back" })]);
  });

  it("is over when the library is closed without a choice, unless there is one in hand", async () => {
    await openLibrary();
    await submit("Cancel");
    await settle();
    expect([isLibraryOpen(), openTool()]).toEqual([false, ["Select"]]);
    await key("a");
    await takeFromLibrary(MOUNTING_HOLE);
    await submit("Choose…");
    await submit("Cancel");
    await settle();
    expect([openTool(), screen.getByText(HOLE_NAME).tagName]).toEqual([["Footprint"], "STRONG"]);
    await key("Escape");
    expect([openTool(), hint()]).toEqual([["Footprint"], "Choose a footprint."]);
    await key("Escape");
    expect(openTool()).toEqual(["Select"]);
  });

  it("tells why there is no picture of it, and places it all the same", async () => {
    const { fake, mouse } = await openLibrary();
    fake.refuse("library_scene", { code: "LIBRARY_UNAVAILABLE", message: "the library cannot be read" });
    await takeFromLibrary(MOUNTING_HOLE);
    await settle();
    expect(note()).toBe("There is no picture of MountingHole_3.2mm_M3. The library cannot be read.");
    await mouse.click([10, 10]);
    await settle();
    expect(sentBoardEdits(fake)).toHaveLength(1);
  });

  it("says why the app refuses it", async () => {
    const { fake, mouse } = await openLibrary();
    await takeFromLibrary(MOUNTING_HOLE);
    fake.refuse("change_apply", { code: "NOT_ALLOWED", message: "An agent is working on this project." });
    await mouse.click([10, 10]);
    await settle();
    expect([note(), openTool()]).toEqual(["An agent is working on this project.", ["Footprint"]]);
    expect(shownBoard().loose).toHaveLength(1);
  });
});

describe("writing on a board", () => {
  it("asks for the text, which follows the pointer and stays for the next place", async () => {
    const { fake, mouse } = await openBoard();
    await key("t");
    await bring("B.SilkS");
    const field = screen.getByLabelText("Text");
    expect([openTool(), document.activeElement, hint()]).toEqual([["Text"], field, "Type the text."]);
    fill("Text", "Rev. 2");
    fireEvent.keyDown(field, { key: "Enter" });
    mouse.move([20.04, 5.01]);
    expect(shownWords()).toEqual(["Rev. 2"]);
    expect(document.querySelector<HTMLElement>(".fl-words")?.style.transform).toContain("scaleX(-1)");
    expect(hint()).toMatch(/It goes on the back print\.$/);
    await key("r");
    await mouse.click([20.04, 5.01]);
    await settle();
    const style = { size: [1, 1], pen: 0.15, italic: false, horizontal: "center", vertical: "center" };
    const text = { layer: "B.SilkS", text: "Rev. 2", place: { at: [20, 5], angle: 90, style, hidden: false } };
    expect(sentBoardEdits(fake)).toEqual([drawn({ texts: [{ id, text }] })]);
    expect(sentBoardLabels(fake)).toEqual(["Add text"]);
    expect([openTool(), screen.getByLabelText<HTMLTextAreaElement>("Text").value]).toEqual([["Text"], "Rev. 2"]);
  });

  it("puts the text away with Escape in its field, and then the tool", async () => {
    await openBoard();
    await key("t");
    fill("Text", "Rev. 2");
    fireEvent.keyDown(screen.getByLabelText("Text"), { key: "Escape" });
    await settle();
    expect([openTool(), screen.getByLabelText<HTMLTextAreaElement>("Text").value]).toEqual([["Text"], ""]);
    fireEvent.keyDown(screen.getByLabelText("Text"), { key: "Escape" });
    await settle();
    expect(openTool()).toEqual(["Select"]);
  });

  it("leaves T to a selected component without a place", async () => {
    const { fake } = await openBoard();
    act(() => itemSelection.set({ selected: [R10], sought: null, origin: null }));
    await settle();
    await key("t");
    expect(openTool()).toEqual(["Select"]);
    expect(fake.calls.some(({ command }) => command === "query_lifted")).toBe(true);
  });
});

describe("drawing on a board", () => {
  const openDrawing = async (shape?: string) => {
    const opened = await openBoard();
    await submit("Draw");
    await bring("F.SilkS");
    if (shape) fill("Shape", shape);
    await settle();
    return opened;
  };
  const drawing = (shape: object) =>
    drawn({ drawings: [{ id, drawing: { layer: "F.SilkS", shape, width: 0.1, filled: false }, net: null }] });

  it("leads a line from corner to corner until a double click, and is ready for the next one", async () => {
    const { fake, renderer, mouse } = await openDrawing();
    expect([openTool(), hint()]).toEqual([["Draw"], "Click where the line begins. It goes on the front print."]);
    await mouse.click([10, 5]);
    await mouse.click([20, 5]);
    mouse.move([20, 12]);
    expect(copper(renderer).map(({ from, to, width }) => [from, to, width])).toEqual([
      [[10, 5], [20, 5], 0.1],
      [[20, 5], [20, 12], 0.1],
    ]);
    await mouse.doubleClick([20, 12]);
    expect(sentBoardEdits(fake)).toEqual([drawing({ type: "lines", points: [[10, 5], [20, 5], [20, 12]] })]);
    expect(sentBoardLabels(fake)).toEqual(["Draw line"]);
    expect([openTool(), hint()]).toEqual([["Draw"], "Click where the line begins. It goes on the front print."]);
  });

  it.each<[string, string, object]>([
    ["Rectangle", "Draw rectangle", { type: "rectangle", from: [10, 5], to: [13, 9] }],
    ["Circle", "Draw circle", { type: "circle", center: [10, 5], radius: 5 }],
  ])("draws a %s with two clicks, and is ready for the next one", async (name, label, shape) => {
    const { fake, renderer, mouse } = await openDrawing(name);
    await mouse.click([10, 5]);
    mouse.move([13, 9]);
    const before = strokes(renderer).filter(({ width }) => width > 0);
    expect(before.length).toBeGreaterThanOrEqual(4);
    const answer = holdBackChanges(fake);
    await mouse.click([13, 9]);
    // It stays in sight until the picture has it.
    expect(strokes(renderer).filter(({ width }) => width > 0)).toEqual(before);
    await answer();
    await settle();
    expect(sentBoardEdits(fake)).toEqual([drawing(shape)]);
    expect(sentBoardLabels(fake)).toEqual([label]);
    expect([openTool(), screen.getByLabelText<HTMLSelectElement>("Shape").selectedOptions[0]?.text]).toEqual([["Draw"], name]);
  });

  it("gives the corners back when the app refuses the drawing", async () => {
    const { fake, mouse } = await openDrawing("Circle");
    fake.refuse("change_apply", { code: "NOT_ALLOWED", message: "An agent is working on this project." });
    await mouse.click([10, 5]);
    await mouse.click([13, 9]);
    await settle();
    expect([note(), hint()]).toEqual([
      "An agent is working on this project.",
      "Click how far the circle reaches. Escape takes the middle back.",
    ]);
  });

  it("offers the edge of the board instead on its layer", async () => {
    const { fake, mouse } = await openDrawing();
    await bring("Edge.Cuts");
    expect(screen.queryByLabelText("Shape")).toBeNull();
    await mouse.click([1, 1]);
    expect([hint(), fake.applied]).toEqual(["What is drawn on this layer is the edge of the board.", []]);
    await submit("Edge of the board");
    for (const corner of [[0, 0], [40, 0], [40, 20]] as [number, number][]) await mouse.click(corner);
    await key("Enter");
    const [[edit] = []] = sentBoardEdits(fake);
    expect(edit).toEqual({
      type: "set_outline",
      outline: { type: "own", shapes: [{ type: "polygon", points: [[0, 0], [40, 0], [40, 20]] }] },
    });
  });
});
