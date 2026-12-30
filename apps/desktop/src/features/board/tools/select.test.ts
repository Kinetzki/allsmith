import { beforeEach, describe, expect, it } from "vitest";

import { IDLE, type Wanted } from "../../../shared/flat/selecting";
import type { FlatTool, Spot } from "../../../shared/flat/tool";
import { itemSelection } from "../../../shared/state/itemSelection";
import { type BoardSubjects, type SelectingOnBoard, selectTool } from "./select";

let state: SelectingOnBoard;
let wanted: Wanted[];

const subjects: BoardSubjects = {
  grid: 1,
  movable: (items) => items.filter((item) => item !== "fixed"),
  withParts: (items) => items,
  anchorOf: () => undefined,
  middleOf: () => undefined,
  inside: () => [],
  move: () => Promise.resolve(undefined),
  removable: (items) => items,
  remove: () => Promise.resolve(undefined),
  open: () => undefined,
  canGrab: (item) => item !== "fixed",
  reach: (next) => {
    wanted.push(next);
    state = { type: "reaching", ...next };
  },
  flip: { key: "f", label: "Flip" },
  unplaced: [],
  showNetOf: () => undefined,
  corners: { grid: 1, change: () => undefined, refuse: () => undefined },
};

const tool = (more: Partial<BoardSubjects> = {}): FlatTool =>
  selectTool(state, (next) => (state = next), { ...subjects, ...more });
const at = (x: number, y: number, item?: string): Spot => ({ at: [x, y], item, perPixel: 0.1 });

beforeEach(() => {
  state = IDLE;
  wanted = [];
  itemSelection.set({ selected: ["a", "b"] });
});

describe("the tool that selects on a board", () => {
  it("asks where things lie before it takes them up, with the one in the hand first", () => {
    tool().grab?.(at(5, 5, "b"));
    expect(wanted).toEqual([{ items: ["b", "a"], from: [5, 5], hold: { degrees: 0, mirrored: false }, isDragged: true }]);
  });

  it("remembers what the user does until the answer comes", () => {
    tool().keys?.m?.(undefined);
    void tool().keys?.r?.(undefined);
    void tool().keys?.f?.(undefined);
    void tool().press?.(at(9, 9), false);
    expect(state).toMatchObject({ type: "reaching", hold: { degrees: 270, mirrored: true }, end: [9, 9], isDragged: false });
  });

  it("drops with the button when it was picked up with the button", () => {
    tool().grab?.(at(5, 5, "a"));
    expect(tool().press).toBeUndefined();
    void tool().drop?.(at(7, 8));
    expect(state).toMatchObject({ end: [7, 8] });
    tool().cancel?.();
    expect(state).toBe(IDLE);
  });

  it("is done with a click when something changes where it lies", () => {
    void tool().keys?.r?.(undefined);
    expect(wanted[0]).toMatchObject({ inPlace: "Turn", hold: { degrees: 90, mirrored: false } });
    expect([tool().press, tool().drop, tool().hint]).toEqual([undefined, undefined, undefined]);
  });

  it("pulls up a rectangle from what cannot be moved", () => {
    tool().grab?.(at(5, 5, "fixed"));
    expect([wanted, state]).toEqual([[], { type: "framing", from: [5, 5] }]);
  });

  it("knows the keys for locks, copper and components beside the board only where they mean something", () => {
    const own = (more?: Partial<BoardSubjects>) => ["l", "u", "t"].filter((key) => tool(more).keys?.[key]);
    expect(own()).toEqual([]);
    const all = { toggleLock: () => Promise.resolve(1), connected: () => ["c", "a"], unplaced: ["b"] };
    expect(own(all)).toEqual(["l", "u", "t"]);
    void tool(all).keys?.u?.(undefined);
    expect(itemSelection.get().selected).toEqual(["a", "b", "c"]);
    void tool(all).keys?.t?.(undefined);
    expect(wanted.map(({ items }) => items)).toEqual([["b"]]);
  });

  it("T-BOARDUI-43 shows with N the net of what is selected, or else of what lies under the pointer", () => {
    const asked: string[] = [];
    const press = (selected: string[], pointer?: Spot) => {
      itemSelection.set({ selected });
      return tool({ showNetOf: (item) => void asked.push(item) }).keys?.n?.(pointer);
    };
    void press(["component:a", "track:b"], at(0, 0, "via:c"));
    void press([], at(0, 0, "pad:component:a:1"));
    expect(asked).toEqual(["track:b", "pad:component:a:1"]);
    expect([press(["component:a"]), press([], at(0, 0, "text:d")), press([], at(0, 0))]).toEqual([false, false, false]);
    expect(asked).toHaveLength(2);
  });
});
