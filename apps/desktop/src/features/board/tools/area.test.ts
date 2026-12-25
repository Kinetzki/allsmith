import { beforeEach, describe, expect, it, vi } from "vitest";

import { board, ITEMS } from "../../../../test/support/electronics";
import type { FlatTool, Spot } from "../../../shared/flat/tool";
import type { OpenBoard } from "../model/open";
import { areaTool, type DrawingArea, type FoundNet, newAreaTool } from "./area";

const FOUND: FoundNet = { answer: Promise.resolve("GND") };
const findNet = vi.fn((item: string | undefined) => (item ? FOUND : undefined));
const close = vi.fn(() => Promise.resolve(undefined));
let state: DrawingArea;

const openWith = (top: string) =>
  ({ board: board(ITEMS.board, "Board"), view: { layers: [], top, open_connections: true }, grid: 1 }) as unknown as OpenBoard;
const tool = (top = "F.Cu"): FlatTool => areaTool(state, openWith(top), (next) => (state = next), { findNet, close });
const click = (x: number, y: number, item?: string, isSecond = false) => {
  const spot: Spot = { at: [x, y], item, perPixel: 0.1 };
  void tool().press?.(spot, isSecond);
};

beforeEach(() => {
  state = newAreaTool();
  vi.clearAllMocks();
});

describe("the tool for areas", () => {
  it("asks for the net of what the first corner lies on, and only of that", () => {
    click(1, 1, "pad");
    click(9, 1, "other");
    expect(findNet.mock.calls).toEqual([["pad"]]);
    expect(state).toMatchObject({ corners: [[1, 1], [9, 1]], found: FOUND });
  });

  it.each<[string, Partial<DrawingArea>]>([
    ["a net was typed", { net: "LED" }],
    ["things are kept out", { use: "keepout" }],
  ])("asks for none when %s", (_, content) => {
    state = { ...state, ...content };
    click(1, 1, "pad");
    expect(findNet).not.toHaveBeenCalled();
    expect(state).toEqual({ ...newAreaTool(), ...content, corners: [[1, 1]] });
  });

  it("does not ask with the second press of the double click that closed the last one", () => {
    click(1, 1, "pad", true);
    expect(findNet).not.toHaveBeenCalled();
    expect(state).toEqual(newAreaTool());
  });

  it("forgets the net together with the first corner", () => {
    click(1, 1, "pad");
    void tool().keys?.Escape?.(undefined);
    expect(state).toEqual(newAreaTool());
  });

  it("closes with all corners", () => {
    state = { ...state, corners: [[0, 0], [9, 0], [9, 9]] };
    void tool().keys?.Enter?.(undefined);
    expect(close.mock.calls).toEqual([[[[0, 0], [9, 0], [9, 9]]]]);
  });

  it("warns of a part without copper, and not of a keep-out", () => {
    const crossed = () => tool().look({ at: [0, 9], item: undefined, perPixel: 0.1 }).hint;
    state = { ...state, corners: [[0, 0], [9, 9], [9, 0]] };
    expect(crossed()).toBe("The outline crosses itself. Like this a part of the area stays empty.");
    state = { ...state, use: "keepout" };
    expect(crossed()).toBeUndefined();
  });

  it("draws in the colour of the layer", () => {
    state = { ...state, corners: [[0, 0], [9, 0]] };
    const colorOn = (top: string) => tool(top).look(undefined).strokes?.[0]?.color;
    expect([colorOn("F.Cu"), colorOn("B.Cu"), colorOn("F.SilkS")]).toEqual([
      [200, 52, 52, 255],
      [77, 127, 196, 255],
      [200, 52, 52, 255],
    ]);
  });

  it("says where the net comes from, and when the layer on top is not for copper", () => {
    const start = "Click the corners of the area, one after the other.";
    expect(tool().hint).toBe(`${start} It gets the net of what the first one lies on.`);
    state = { ...state, net: "GND" };
    expect(tool().hint).toBe(start);
    expect(tool("F.SilkS").hint).toBe(`${start} It goes on the front copper, because no copper is on top.`);
  });
});
