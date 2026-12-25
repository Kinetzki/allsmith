import { beforeEach, describe, expect, it, vi } from "vitest";

import type { Board, TrackPreview } from "../../../shared/contract";
import type { FlatTool, Spot } from "../../../shared/flat/tool";
import type { OpenBoard } from "../model/open";
import { newTrack, type Tracking, trackTool, withoutLostPieces } from "./track";

const boardWith = (copper_layers: number) =>
  ({ board: { copper_layers }, view: { top: "F.Cu", hidden: [] } }) as unknown as OpenBoard & { board: Board };

const at = (x: number, y: number): Spot => ({ at: [x, y], item: undefined, perPixel: 0.1 });

const actions = {
  follow: vi.fn(),
  press: vi.fn(() => Promise.resolve(undefined)),
  finish: vi.fn(() => Promise.resolve(undefined)),
  changeLayer: vi.fn(() => Promise.resolve(undefined)),
  takeBack: vi.fn(() => Promise.resolve()),
};

let state: Tracking;

const tool = (layers = 2): FlatTool => trackTool(state, boardWith(layers), (next) => (state = next), actions);
const begun = (more: Partial<Tracking> = {}): Tracking => ({ ...newTrack(), start: [1, 1], layer: "F.Cu", ...more });

const preview = (more: Partial<TrackPreview> = {}): TrackPreview => ({
  start: { at: [1, 1], item: "pad:component:c:1" },
  end: { at: [4, 1], item: null },
  layer: "F.Cu",
  net: "OUT",
  tracks: [{ id: "new", net: "OUT", layer: "F.Cu", width: 0.2, from: [1, 1], to: [4, 1] }],
  via: null,
  problems: [],
  ...more,
});

beforeEach(() => {
  vi.clearAllMocks();
  state = newTrack();
});

describe("T-BOARDUI-02: the tool that draws tracks, on its own", () => {
  it("shows only the place where it would begin before the first click", () => {
    state = { ...state, preview: preview() };
    const look = tool().look?.(at(1, 1));
    expect(look?.strokes).toBeUndefined();
    expect(look?.hovered).toBe("pad:component:c:1");
    // The four sides of a small square.
    expect(look?.aim).toHaveLength(4);
  });

  it("knows only the slash before the first click, so that the other keys keep their meaning", () => {
    expect(Object.keys(tool().keys ?? {})).toEqual(["/", "shift+/"]);
  });

  it("bends the other way with the slash, and back", () => {
    tool().keys?.["/"]?.(undefined);
    expect(state.bend).toBe("diagonal");
    tool().keys?.["shift+/"]?.(undefined);
    expect(state.bend).toBe("straight");
  });

  it("goes to the other side at once where there is only one", () => {
    state = begun();
    tool().keys?.v?.(at(3, 3));
    expect(actions.changeLayer).toHaveBeenCalledWith(at(3, 3), "B.Cu");
    expect(state.leaving).toBeUndefined();
  });

  it("asks for the layer where there are several, and the next click only takes that back", () => {
    state = begun();
    tool(4).keys?.v?.(at(3, 3));
    expect(actions.changeLayer).not.toHaveBeenCalled();
    expect(state.leaving).toEqual(at(3, 3));
    expect(tool(4).hint).toBe("Choose the layer on which it goes on.");
    void tool(4).press?.(at(5, 5), false);
    expect(actions.press).not.toHaveBeenCalled();
    expect(state).toMatchObject({ leaving: undefined, start: [1, 1] });
  });

  it("closes the question with Escape first and then puts the track away, keeping how it bends", () => {
    state = begun({ leaving: at(3, 3), bend: "diagonal" });
    tool(4).keys?.Escape?.(undefined);
    expect(state).toMatchObject({ leaving: undefined, start: [1, 1] });
    const before = state.track;
    tool(4).keys?.Escape?.(undefined);
    expect(state).toMatchObject({ start: null, layer: null, bend: "diagonal" });
    expect(state.track).not.toBe(before);
  });

  it("takes the last pieces back, or puts a track away of which nothing is laid", () => {
    const laid = [{ items: ["track:a"], start: [0, 0] as [number, number], layer: "F.Cu", revision: 4 }];
    state = begun({ laid });
    tool().keys?.Backspace?.(undefined);
    expect(actions.takeBack).toHaveBeenCalledOnce();
    state = begun();
    tool().keys?.Backspace?.(undefined);
    expect(actions.takeBack).toHaveBeenCalledOnce();
    expect(state.start).toBeNull();
  });

  it("names the first problem and shows what is in the way, never its own pieces", () => {
    const problems = [
      { kind: "clearance", text: "too close to R2", at: [3, 1], items: ["track:new", "pad:component:r2:1"] },
      { kind: "clearance", text: "second", at: [4, 1], items: ["track:new", "track:other"] },
    ] as unknown as TrackPreview["problems"];
    state = begun({ preview: preview({ problems }) });
    expect(tool().hint).toBe("Too close to R2.");
    expect(tool().look?.(at(4, 1)).hovered).toBe("pad:component:r2:1");
  });
});

describe("pieces that are gone", () => {
  const first = { items: ["track:a", "track:b"], start: [0, 0] as [number, number], layer: "F.Cu", revision: 4 };
  const second = { items: ["track:c"], start: [2, 0] as [number, number], layer: "B.Cu", revision: 5 };
  const after = (present: string[], revision: number) =>
    withoutLostPieces(begun({ start: [5, 0], laid: [first, second] }), (item) => present.includes(item), revision);

  it.each([
    ["nothing is gone", ["track:a", "track:b", "track:c"], 6, [5, 0], 2],
    ["the last ones are gone", ["track:a", "track:b"], 6, [2, 0], 1],
    ["all are gone", [], 6, [0, 0], 0],
    ["one of two is still there", ["track:a"], 6, [2, 0], 1],
    ["the project does not have them yet", ["track:a", "track:b"], 4, [5, 0], 2],
  ])("goes on from the right place when %s", (_, present, revision, start, laid) => {
    const next = after(present as string[], revision as number);
    expect(next.start).toEqual(start);
    expect(next.laid).toHaveLength(laid as number);
  });
});
