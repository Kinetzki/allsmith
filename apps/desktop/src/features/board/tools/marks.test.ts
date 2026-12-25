import { beforeEach, describe, expect, it, vi } from "vitest";

import { board, ITEMS } from "../../../../test/support/electronics";
import type { BoardText, Shape } from "../../../shared/contract";
import type { FlatTool, Spot } from "../../../shared/flat/tool";
import type { Vec2 } from "../../../shared/geometry/vector";
import type { OpenBoard } from "../model/open";
import { type Drawing, drawTool, newDrawingTool } from "./draw";
import { NO_TEXT, textTool, type Writing } from "./text";

const openWith = (top: string | null) =>
  ({ board: board(ITEMS.board, "Board"), view: { layers: [], top, open_connections: true }, grid: 1 }) as unknown as OpenBoard;
const at = (x: number, y: number): Spot => ({ at: [x, y], item: undefined, perPixel: 0.1 });

describe("the tool for texts on a board", () => {
  let state: Writing;
  const send = vi.fn((_: BoardText) => Promise.resolve(1));
  const tool = (top: string | null = "F.SilkS"): FlatTool => textTool(state, openWith(top), (next) => (state = next), send);

  beforeEach(() => {
    state = { ...NO_TEXT, typed: " Blinker\nRev. 2 " };
    vi.clearAllMocks();
  });

  it("needs words first", () => {
    state = { ...NO_TEXT, typed: "  " };
    void tool().press?.(at(1, 1), false);
    expect([send.mock.calls, tool().hint, tool().look(at(1, 1))]).toEqual([[], "Type the text.", {}]);
  });

  it("writes them around the nearest point of the grid, 1 mm high and with lines of 0.15 mm", () => {
    void tool().press?.(at(3.3, 4.6), false);
    void tool().press?.(at(3.3, 4.6), true);
    const style = { size: [1, 1], pen: 0.15, italic: false, horizontal: "center", vertical: "center" };
    const place = { at: [3, 5], angle: 0, style, hidden: false };
    expect(send.mock.calls).toEqual([
      [{ id: expect.any(String), text: { layer: "F.SilkS", text: "Blinker\nRev. 2", place } }],
    ]);
    expect(state.typed).toBe(" Blinker\nRev. 2 ");
  });

  it.each<[string | null, string, "front" | "back", string]>([
    ["F.Cu", "F.Cu", "front", "It goes on the front copper."],
    ["B.SilkS", "B.SilkS", "back", "It goes on the back print."],
    ["Dwgs.User", "Dwgs.User", "front", "It goes on the drawings."],
    ["Edge.Cuts", "F.SilkS", "front", "It goes on the front print, because the edge takes none."],
    [null, "F.SilkS", "front", "It goes on the front print, because no layer is on top."],
  ])("with %s on top writes on %s, seen from the %s", (top, layer, side, hint) => {
    expect(tool(top).hint).toBe(`Click where the middle of the text goes. R turns it. ${hint}`);
    expect(tool(top).look(at(0, 0)).words).toMatchObject([{ text: "Blinker\nRev. 2", at: [0, 0], side, size: 1 }]);
    void tool(top).press?.(at(0, 0), false);
    expect(send.mock.calls[0]?.[0].text.layer).toBe(layer);
  });

  it("turns them with R, and keeps them on their side", () => {
    void tool().keys?.r?.(undefined);
    expect(tool().keys?.x).toBeUndefined();
    expect(tool().keys?.f).toBeUndefined();
    expect(tool("B.SilkS").look(at(0, 0)).words).toMatchObject([{ turn: 90, side: "back" }]);
    void tool("B.SilkS").press?.(at(0, 0), false);
    expect(send.mock.calls[0]?.[0].text.place.angle).toBe(90);
  });

  it("puts them away with Escape, and then leaves the key to the toolbar", () => {
    void tool().keys?.Escape?.(undefined);
    expect([state, tool().keys]).toEqual([NO_TEXT, undefined]);
  });
});

describe("the tool that draws", () => {
  let state: Drawing;
  const send = vi.fn((_layer: string, _shape: Shape) => Promise.resolve(1));
  const tool = (top = "F.SilkS"): FlatTool => drawTool(state, openWith(top), (next) => (state = next), send);
  const click = (x: number, y: number, isSecond = false) => void tool().press?.(at(x, y), isSecond);
  const lines = (pointer: Spot) => (tool().look(pointer).strokes ?? []).map(({ from, to }) => [from, to]);

  beforeEach(() => {
    state = newDrawingTool();
    vi.clearAllMocks();
  });

  const POINTS: Vec2[] = [[0, 0], [10, 0], [10, 5]];
  const draw = () => {
    for (const point of POINTS) click(...point);
  };

  it.each<[string, () => void, Shape]>([
    ["a double click", () => click(10, 5, true), { type: "lines", points: POINTS }],
    ["Enter", () => void tool().keys?.Enter?.(undefined), { type: "lines", points: POINTS }],
    ["a click on its first corner", () => click(0.4, 0.3), { type: "polygon", points: POINTS }],
  ])("ends a line with %s", (_, end, shape) => {
    draw();
    end();
    expect(send.mock.calls).toEqual([["F.SilkS", shape]]);
  });

  it("takes a line of one piece, and none of a single point", () => {
    click(1, 1);
    click(1, 1, true);
    void tool().keys?.Enter?.(undefined);
    expect(send).not.toHaveBeenCalled();
    click(5, 1);
    void tool().keys?.Enter?.(undefined);
    expect(send.mock.calls).toEqual([["F.SilkS", { type: "lines", points: [[1, 1], [5, 1]] }]]);
  });

  it("shows a line as wide as it will be, without a side that would close it", () => {
    click(0, 0);
    click(10, 0);
    const { strokes = [], aim = [] } = tool().look(at(10, 5));
    expect(strokes).toEqual([{ from: [0, 0], to: [10, 0], width: 0.1, color: [242, 237, 161, 255] }]);
    expect(aim.slice(0, -4).map(({ from, to, width }) => [from, to, width])).toEqual([[[10, 0], [10, 5], 0.1]]);
  });

  it("draws a rectangle between two corners", () => {
    state = newDrawingTool("rectangle");
    click(8.2, 6.1);
    expect(lines(at(3, 2))).toEqual([[[8, 6], [3, 6]], [[3, 6], [3, 2]], [[3, 2], [8, 2]], [[8, 2], [8, 6]]]);
    click(3, 2);
    expect(send.mock.calls).toEqual([["F.SilkS", { type: "rectangle", from: [8, 6], to: [3, 2] }]]);
  });

  it("draws a circle around the first place through the second", () => {
    state = newDrawingTool("circle");
    click(10, 10);
    const around = lines(at(13, 14)).map(([from = [0, 0]]) => Math.hypot(from[0] - 10, from[1] - 10));
    expect([Math.min(...around), Math.max(...around)].map((radius) => Number(radius.toFixed(9)))).toEqual([5, 5]);
    click(13, 14);
    expect(send.mock.calls).toEqual([["F.SilkS", { type: "circle", center: [10, 10], radius: 5 }]]);
  });

  it.each<[Drawing["shape"], Vec2]>([
    ["rectangle", [8, 1]],
    ["rectangle", [1, 8]],
    ["circle", [1.2, 0.9]],
  ])("draws no %s without a surface", (shape, to) => {
    state = newDrawingTool(shape);
    click(1, 1);
    click(1, 1, true);
    click(...to);
    expect(send).not.toHaveBeenCalled();
    expect(state.corners).toEqual([[1, 1]]);
  });

  it.each<Drawing["shape"]>(["line", "rectangle", "circle"])("takes the first click of a %s back with Escape", (shape) => {
    state = newDrawingTool(shape);
    click(1, 1);
    void tool().keys?.Escape?.(undefined);
    expect(state).toEqual(newDrawingTool(shape));
    expect(tool().keys?.Escape).toBeUndefined();
  });

  it("does not begin anew with the second press of the double click that finished it", () => {
    state = newDrawingTool("rectangle");
    click(5, 5, true);
    expect(state.corners).toEqual([]);
  });

  it("draws nothing on the layer of the edge, and says why", () => {
    void tool("Edge.Cuts").press?.(at(1, 1), false);
    expect([state.corners, tool("Edge.Cuts").hint]).toEqual([[], "What is drawn on this layer is the edge of the board."]);
  });

  it("says what to do next, and on which layer", () => {
    expect(tool("B.Fab").hint).toBe("Click where the line begins. It goes on the back body.");
    draw();
    expect(tool().hint).toMatch(/^Click twice or press Enter to end the line, or click its first corner/);
    state = newDrawingTool("circle");
    expect(tool().hint).toBe("Click the middle of the circle. It goes on the front print.");
    click(1, 1);
    expect(tool().hint).toMatch(/^Click how far the circle reaches/);
  });
});
