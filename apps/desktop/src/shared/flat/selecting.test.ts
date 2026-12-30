import { beforeEach, describe, expect, it } from "vitest";

import type { Vec2 } from "../geometry/vector";
import { itemSelection } from "../state/itemSelection";
import { session } from "../state/session";
import type { Box } from "./box";
import { IDLE, type Move, type Selecting, selectingTool, type Subjects, withoutLost } from "./selecting";
import type { FlatTool, Spot } from "./tool";

/** Things on a grid of 1 mm. The handle of `a` only moves along with it, and its text beside the grid also without it. */
const PLACES: Record<string, Vec2> = { a: [10, 10], b: [20, 14], "a-text": [10.3, 11.4] };
const NOTHING = Promise.resolve(undefined);

let state: Selecting;
let moves: [Move, string][];
let duplicated: Move[];
let removed: string[][];
let asked: [Box, boolean][];
let openings: number;

const subjects: Subjects = {
  grid: 1,
  movable: (items) => {
    const moved = new Set(items.map((item) => (item === "a-handle" ? "a" : item)));
    return [...moved].filter((item) => item in PLACES && !(item === "a-text" && moved.has("a")));
  },
  withParts: (items) => items.flatMap((item) => (item === "a" ? ["a", "a-handle"] : item)),
  anchorOf: (item) => PLACES[item],
  middleOf: (items) => (items.length === 2 ? [15, 12] : PLACES[items[0] ?? ""]),
  inside: (box, isTouching) => {
    asked.push([box, isTouching]);
    return ["a", "b"];
  },
  move: (move, label) => {
    moves.push([move, label]);
    return NOTHING;
  },
  copyable: (items) => items.filter((item) => item !== "a-text"),
  duplicate: (move) => {
    duplicated.push(move);
    return NOTHING;
  },
  removable: (items) => items.filter((item) => item !== "a-handle"),
  remove: (items) => {
    removed.push(items);
    return NOTHING;
  },
  open: () => (openings += 1),
};

const toolFor = (known: Subjects): FlatTool => selectingTool(state, (next) => (state = next), known);
const tool = (): FlatTool => toolFor(subjects);
const at = (x: number, y: number, item?: string): Spot => ({ at: [x, y], item, perPixel: 0.1 });
const select = (...selected: string[]) => itemSelection.set({ selected });
const selected = () => itemSelection.get().selected;
const press = (key: string, pointer?: Spot) => tool().keys?.[key]?.(pointer);
const carried = (pointer: Spot) => tool().look(pointer).carried;

beforeEach(() => {
  state = IDLE;
  moves = [];
  duplicated = [];
  removed = [];
  asked = [];
  openings = 0;
  select();
});

describe("a click", () => {
  it("selects what is there, and nothing beside everything", () => {
    tool().click?.(at(10, 10, "a"), false);
    tool().click?.(at(20, 14, "b"), true);
    expect(selected()).toEqual(["a", "b"]);
    tool().click?.(at(0, 0), false);
    expect(selected()).toEqual([]);
  });

  it("shows before what it is meant for", () => {
    expect(tool().look(at(10, 10, "a"))).toEqual({ hovered: "a" });
    expect(tool().look(undefined)).toEqual({ hovered: undefined });
  });

  it("goes by what it is meant for where that is not what is drawn", () => {
    const covered = () => toolFor({ ...subjects, meantAt: ({ item }) => (item === "copper" ? "a" : item) });
    expect(covered().look(at(10, 10, "copper"))).toEqual({ hovered: "a" });
    expect(covered().look(undefined)).toEqual({ hovered: undefined });
    covered().click?.(at(10, 10, "copper"), false);
    expect(selected()).toEqual(["a"]);
    // With the pointer on it, it is held where it was taken, so that it does not jump.
    void covered().keys?.m?.(at(10.4, 10.4, "copper"));
    expect(carried(at(10.4, 10.4))).toMatchObject({ what: ["a", "a-handle"], by: [0, 0] });
    state = IDLE;
    select();
    covered().grab?.(at(10.2, 9.9, "copper"));
    expect([selected(), carried(at(13.2, 9.9))?.by]).toEqual([["a"], [3, 0]]);
  });

  it("opens the details when it is a double one, as long as something is there", () => {
    tool().open?.();
    expect(openings).toBe(0);
    select("a");
    tool().open?.();
    press("e");
    expect(openings).toBe(2);
  });
});

describe("a drag", () => {
  it("moves what is not selected yet, and then it is", () => {
    select("b");
    tool().grab?.(at(10.2, 9.9, "a"));
    expect(selected()).toEqual(["a"]);
    expect(carried(at(13.6, 9.9))).toEqual({
      what: ["a", "a-handle"],
      by: [3, 0],
      hold: { degrees: 0, mirrored: false },
      around: [10, 10],
    });
    tool().drop?.(at(13.6, 9.9));
    expect(moves).toEqual([
      [{ items: ["a"], by: [3, 0], hold: { degrees: 0, mirrored: false }, around: [10, 10] }, "Move"],
    ]);
    expect(state).toEqual(IDLE);
  });

  it("moves everything that is selected, also by a handle of it", () => {
    select("a", "b");
    tool().grab?.(at(10, 10, "a-handle"));
    expect(carried(at(9, 12))).toMatchObject({ what: ["a", "a-handle", "b"], by: [-1, 2], around: [15, 12] });
  });

  it("moves everything that is selected also by a text that goes along with one of them", () => {
    select("a-text", "a", "b");
    tool().grab?.(at(10.3, 11.4, "a-text"));
    expect(selected()).toEqual(["a-text", "a", "b"]);
    expect(carried(at(12.3, 11.4))).toMatchObject({ what: ["a", "a-handle", "b"], by: [2, 0] });
  });

  it("moves a text alone when only the thing that it belongs to is selected", () => {
    select("a");
    tool().grab?.(at(10.3, 11.4, "a-text"));
    expect(selected()).toEqual(["a-text"]);
    expect(carried(at(12.3, 11.4))?.what).toEqual(["a-text"]);
  });

  it("brings what lies beside the grid onto it", () => {
    tool().grab?.(at(10.3, 11.4, "a-text"));
    expect(carried(at(11.3, 11.4))?.by).toEqual([0.7, -0.4]);
  });

  it("changes nothing when everything is back where it was", () => {
    tool().grab?.(at(10, 10, "a"));
    tool().drop?.(at(10.3, 10.3));
    expect(moves).toEqual([]);
    expect(state).toEqual(IDLE);
  });

  it("turns and mirrors on the way", () => {
    tool().grab?.(at(10, 10, "a"));
    press("r");
    press("x");
    tool().drop?.(at(10, 10));
    expect(moves[0]?.[0]).toEqual({ items: ["a"], by: [0, 0], hold: { degrees: 270, mirrored: true }, around: [10, 10] });
  });

  it("lets go of everything when the system takes the pointer away", () => {
    tool().grab?.(at(10, 10, "a"));
    tool().cancel?.();
    expect(state).toEqual(IDLE);
    expect(tool().drop).toBeUndefined();
  });

  it.each<[string, Vec2, boolean]>([
    ["takes what lies in the rectangle", [30, 20], false],
    ["takes what the rectangle touches, from right to left", [-4, 20], true],
  ])("from an empty place %s", (_, to, isTouching) => {
    select("b");
    tool().grab?.(at(0, 0));
    expect(tool().look(at(...to)).strokes?.length).toBeGreaterThan(3);
    tool().drop?.(at(...to));
    expect(asked).toEqual([[{ min: [Math.min(0, to[0]), 0], max: [Math.max(0, to[0]), 20] }, isTouching]]);
    expect(selected()).toEqual(["a", "b"]);
    expect(state).toEqual(IDLE);
  });
});

describe("the keys", () => {
  it("know nothing to do without a selection", () => {
    expect(Object.keys(tool().keys ?? {})).toEqual([]);
    expect(tool().nudge).toBeUndefined();
  });

  it("pick up what is selected, and a press drops it", () => {
    select("a");
    press("m", at(10.4, 10, "a-handle"));
    expect(tool().drop).toBeUndefined();
    expect(carried(at(12.4, 10))?.by).toEqual([2, 0]);
    tool().press?.(at(12.4, 10), false);
    expect(moves).toHaveLength(1);
    expect(state).toEqual(IDLE);
  });

  it("pick it up where a text of it is that is selected as well", () => {
    select("a", "a-text");
    press("m", at(10.3, 11.4, "a-text"));
    expect(carried(at(12.3, 11.4))).toMatchObject({ what: ["a", "a-handle"], by: [2, 0] });
  });

  it("bring what is picked up from afar to the pointer", () => {
    select("a");
    press("m", at(40, 40));
    expect(carried(at(41, 42))?.by).toEqual([31, 32]);
    expect(tool().look(undefined).carried?.by).toEqual([0, 0]);
  });

  it.each([
    ["r", "Turn", { degrees: 90, mirrored: false }],
    ["x", "Mirror", { degrees: 0, mirrored: true }],
  ])("change where it stands: %s", (key, label, hold) => {
    select("a", "b");
    press(key);
    // Around (15, 12), the place of `a` stays on the grid, so that nothing has to move as well.
    expect(moves).toEqual([[{ items: ["a", "b"], by: [0, 0], hold, around: [15, 12] }, label]]);
  });

  it("turn what lies beside the grid without moving it", () => {
    select("a-text");
    press("r");
    expect(moves[0]?.[0]).toEqual({ items: ["a-text"], by: [0, 0], hold: { degrees: 90, mirrored: false }, around: [10.3, 11.4] });
  });

  it("move by one step of the grid", () => {
    select("a", "b");
    tool().nudge?.([0, -1]);
    expect(moves[0]?.[0]).toMatchObject({ items: ["a", "b"], by: [0, -1] });
  });

  it("delete what can go on its own", () => {
    select("a", "a-handle", "b");
    press("Delete");
    expect(removed).toEqual([["a", "b"]]);
    select("a-handle");
    expect(tool().keys?.Delete).toBeUndefined();
  });

  it("do nothing twice while the first change is still on its way", () => {
    select("a");
    session.set({ pending: 1 });
    expect([press("r"), press("x"), press("Delete")]).toEqual([false, false, false]);
    session.set({ pending: 0 });
    expect([moves, removed]).toEqual([[], []]);
  });
});

describe("copies", () => {
  it("follow the pointer until Escape, and each press leaves one", () => {
    select("a", "b");
    press("ctrl+d", at(10.2, 9.9, "a"));
    expect(tool().hint).toBe("Click where each copy goes. R turns it, X mirrors it.");
    expect(carried(at(13.2, 9.9))).toEqual({
      what: ["a", "a-handle", "b"],
      isCopy: true,
      by: [3, 0],
      hold: { degrees: 0, mirrored: false },
      around: [15, 12],
    });
    void tool().press?.(at(13.2, 9.9), false);
    void tool().press?.(at(13.2, 9.9), true);
    press("r");
    void tool().press?.(at(10.2, 19.9), false);
    const [first, second, ...others] = duplicated;
    expect(first).toEqual({ items: ["a", "b"], by: [3, 0], hold: { degrees: 0, mirrored: false }, around: [15, 12] });
    expect(second).toMatchObject({ items: ["a", "b"], hold: { degrees: 90, mirrored: false } });
    expect([others, moves]).toEqual([[], []]);
    press("Escape");
    expect(state).toBe(IDLE);
  });

  it("come to the pointer from afar", () => {
    select("a");
    press("ctrl+d", at(50.2, 40.1));
    expect(carried(at(50.2, 40.1))).toMatchObject({ by: [40, 30], isCopy: true });
  });

  it("are not made of what cannot stand alone", () => {
    select("a-text", "b");
    press("ctrl+d", at(10.3, 11.4, "a-text"));
    expect(carried(at(20, 15))).toMatchObject({ what: ["b"], by: [0, 1] });
    state = IDLE;
    select("a-text");
    expect(tool().keys?.["ctrl+d"]).toBeUndefined();
    expect(tool().keys?.m).toBeDefined();
  });
});

describe("what is gone meanwhile", () => {
  const load = (...items: string[]): Selecting => ({
    type: "carrying",
    load: { items, lifted: subjects.withParts(items), from: undefined, anchor: [0, 0], around: [0, 0] },
    hold: { degrees: 90, mirrored: false },
    isDragged: true,
  });

  it("is let go, and the rest is still carried", () => {
    expect(withoutLost(load("a", "b"), (item) => item === "b")).toEqual(load("b"));
    expect(withoutLost(load("a"), () => false)).toEqual(IDLE);
  });

  it("changes nothing when all is there", () => {
    const state = load("a");
    expect(withoutLost(state, () => true)).toBe(state);
    expect(withoutLost(IDLE, () => false)).toBe(IDLE);
  });
});
