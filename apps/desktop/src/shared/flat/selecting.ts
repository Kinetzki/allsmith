import type { Vec2 } from "../geometry/vector";
import { clickItem, itemSelection } from "../state/itemSelection";
import { isChanging } from "../state/session";
import type { Box } from "./box";
import { difference, isSamePlace, snapped, sum } from "./grid";
import { flipped, type Hold, heldAround, turnedOn, UPRIGHT } from "./hold";
import { rectangleOf, rectangleStrokes } from "./rectangle";
import type { Answer, FlatTool, Spot, Stroke } from "./tool";

export type Selecting =
  | { type: "idle" }
  /** A rectangle is pulled up from here. */
  | { type: "framing"; from: Vec2 }
  | Carrying;

interface Carrying {
  type: "carrying";
  load: Load;
  hold: Hold;
  /** With the button held down. */
  isDragged: boolean;
  /** Whether it stays where it lies, and copies of it are placed until Escape. */
  isCopied?: boolean | undefined;
}

type Become = (next: Selecting) => void;

/** What is being moved. All places are those before the move. */
export interface Load {
  items: string[];
  /** All of them with whatever belongs to them, by the names that the picture has for it. */
  lifted: string[];
  /** Where the pointer took hold of it. Without it, the anchor follows the pointer. */
  from: Vec2 | undefined;
  /** The place that has to lie on the grid. */
  anchor: Vec2;
  /** What it is turned and mirrored around. */
  around: Vec2;
  /** Lines between what is moved and what stays. */
  tethers?: Tether[];
}

export interface Tether {
  line: Stroke;
  /** Which of its two ends goes along. */
  moves: [boolean, boolean];
}

/** Something to be moved as soon as it is known where it lies. */
export interface Wanted {
  /** The one that was taken hold of comes first. */
  items: string[];
  /** Where the pointer took hold of it, if it did. */
  from: Vec2 | undefined;
  hold: Hold;
  /** With the button held down. */
  isDragged: boolean;
  /** What a change is called that leaves it where it lies. Without a name, it follows the pointer. */
  inPlace?: string;
}

export interface Move {
  items: string[];
  by: Vec2;
  hold: Hold;
  around: Vec2;
}

/** What there is to select on a page or board, and what can be done with it. */
export interface Subjects {
  /** Distance of the points on which everything lies, in millimetres. */
  grid: number;
  /** What a click there is meant for. Without it, that is always what is drawn on top. */
  meantAt?(spot: Spot): string | undefined;
  /** What moves when these are moved, each once. For a pin that is its component. */
  movable(items: string[]): string[];
  /** The other way around: these, and what the picture has names of its own for, although it goes with them. */
  withParts(items: string[]): string[];
  anchorOf(item: string): Vec2 | undefined;
  /** What the items are turned around. */
  middleOf(items: string[]): Vec2 | undefined;
  inside(box: Box, isTouching: boolean): string[];
  move(move: Move, label: string): Answer;
  /** Those of the movable ones that can be duplicated. Without an answer, that is none. */
  copyable?(items: string[]): string[];
  /** Puts copies there. */
  duplicate?(move: Move): Answer;
  /** Those that can be deleted on their own. */
  removable(items: string[]): string[];
  remove(items: string[]): Answer;
  /** Turns to the details of what is selected. */
  open(): void;
  /** Whether a drag that begins on this item moves it. Without an answer it does. */
  canGrab?(item: string): boolean;
  /** Finds out where things lie that only the app knows, and goes on from there. Then `anchorOf` is never asked. */
  reach?(wanted: Wanted): void;
  /** The key that turns things over, and what that is called. Without it, X mirrors them. */
  flip?: Flip;
}

interface Flip {
  key: string;
  label: string;
}

export const IDLE: Selecting = { type: "idle" };
const MIRROR: Flip = { key: "x", label: "Mirror" };

/**
 * Selects by click and by rectangle, and moves, turns, mirrors and deletes what is selected. It has to be made
 * anew when the selection changes.
 */
export function selectingTool(state: Selecting, become: Become, subjects: Subjects): FlatTool {
  switch (state.type) {
    case "idle":
      return idle(become, subjects);
    case "framing":
      return framing(state.from, become, subjects);
    case "carrying":
      return carrying(state, become, subjects);
  }
}

/** What is left to carry when a part of it is gone, for example because an agent deleted it. */
export function withoutLost(state: Selecting, has: (item: string) => boolean): Selecting {
  if (state.type !== "carrying") return state;
  const { load } = state;
  const items = load.items.filter(has);
  if (items.length === load.items.length) return state;
  return items.length === 0 ? IDLE : { ...state, load: { ...load, items, lifted: load.lifted.filter(has) } };
}

/** Tells the user why less is carried than before. */
export const lossNote = (left: Selecting): string =>
  `${left.type === "carrying" ? "A part of what you are moving" : "What you were moving"} was deleted meanwhile.`;

const select = (selected: string[]) => itemSelection.set({ selected, sought: null, origin: null });

function idle(become: Become, subjects: Subjects): FlatTool {
  const { selected } = itemSelection.get();
  const items = subjects.movable(selected);
  const around = subjects.middleOf(items);
  const removable = subjects.removable(selected);
  const { reach, flip = MIRROR } = subjects;
  const isMovable = reach ? items.length > 0 : around !== undefined;
  const meantAt = (spot: Spot) => (subjects.meantAt ? subjects.meantAt(spot) : spot.item);

  const copyable = subjects.copyable?.(items) ?? [];

  const pickUp = (
    carried: string[],
    held: string | undefined,
    from: Vec2 | undefined,
    isDragged: boolean,
    isCopied?: boolean,
  ) => {
    if (reach) return reach({ items: heldFirst(carried, held), from, hold: UPRIGHT, isDragged });
    const anchor = held && subjects.anchorOf(held);
    const middle = subjects.middleOf(carried);
    if (!anchor || !middle) return;
    const load = { items: carried, lifted: subjects.withParts(carried), from, anchor, around: middle };
    become({ type: "carrying", load, hold: UPRIGHT, isDragged, isCopied });
  };

  /** The one of them that the pointer takes hold of. A text is not among them when its component goes along as well. */
  const heldAt = (item: string | undefined): string | undefined => {
    const own = item ? subjects.movable([item]) : [];
    return own.find((one) => items.includes(one)) ?? (item && selected.includes(item) ? items[0] : undefined);
  };

  /** Where the pointer is on one of them, it takes hold of that one there. Otherwise the first one comes to it. */
  const takeUp = (carried: string[], pointer: Spot | undefined, isCopied?: boolean) => {
    const held = carried.find((item) => item === heldAt(pointer && meantAt(pointer)));
    pickUp(carried, held ?? carried[0], held ? pointer?.at : undefined, false, isCopied);
  };

  const changeInPlace = (hold: Hold, label: string): Answer | false | void => {
    // The same thing would be done twice if the key counted again while the first change is still on its way.
    if (isChanging()) return false;
    if (reach) return reach({ items, from: undefined, hold, isDragged: false, inPlace: label });
    const anchor = items[0] && subjects.anchorOf(items[0]);
    if (!anchor || !around) return false;
    // What lay beside the grid before, as most texts of components do, has no reason to move.
    const isOnGrid = isSamePlace(anchor, snapped(anchor, subjects.grid));
    const by: Vec2 = isOnGrid ? distance({ from: anchor, anchor, around }, hold, anchor, subjects.grid) : [0, 0];
    return subjects.move({ items, by, hold, around }, label);
  };

  return {
    look: (pointer) => ({ hovered: pointer && meantAt(pointer) }),
    click: (spot, extend) => clickItem(meantAt(spot), extend),
    grab: (spot) => {
      const { at } = spot;
      const item = meantAt(spot);
      if (!item || subjects.canGrab?.(item) === false) return become({ type: "framing", from: at });
      const held = heldAt(item);
      if (held) return pickUp(items, held, at, true);
      const own = subjects.movable([item]);
      select(own);
      pickUp(own, own[0], at, true);
    },
    open: () => {
      if (itemSelection.get().selected.length > 0) subjects.open();
    },
    nudge: around && ((direction) => {
      const by: Vec2 = [direction[0] * subjects.grid, direction[1] * subjects.grid];
      void subjects.move({ items, by, hold: UPRIGHT, around }, "Move");
    }),
    keys: {
      ...(isMovable && {
        m: (pointer) => takeUp(items, pointer),
        r: () => changeInPlace(turnedOn(UPRIGHT), "Turn"),
        [flip.key]: () => changeInPlace(flipped(UPRIGHT), flip.label),
      }),
      ...(copyable.length > 0 && { "ctrl+d": (pointer) => takeUp(copyable, pointer, true) }),
      ...(selected.length > 0 && { e: subjects.open }),
      ...(removable.length > 0 && { Delete: () => !isChanging() && subjects.remove(removable) }),
    },
  };
}

const heldFirst = (items: string[], held: string | undefined): string[] =>
  held && held !== items[0] ? [held, ...items.filter((item) => item !== held)] : items;

const framing = (from: Vec2, become: Become, subjects: Subjects): FlatTool => ({
  look: (pointer) => (pointer ? { strokes: rectangleStrokes(rectangleOf(from, pointer.at), pointer.perPixel) } : {}),
  drop: ({ at }) => {
    const { box, isTouching } = rectangleOf(from, at);
    select(subjects.inside(box, isTouching));
    become(IDLE);
  },
  cancel: () => become(IDLE),
  keys: { Escape: () => become(IDLE) },
});

function carrying(state: Carrying, become: Become, subjects: Subjects): FlatTool {
  const { load, hold, isDragged, isCopied } = state;
  const { items, lifted, around, tethers = [] } = load;
  const { flip = MIRROR } = subjects;
  const drop = ({ at }: Spot): Answer | void => {
    become(IDLE);
    return putDown(load, hold, at, subjects);
  };
  // A double click means one of them.
  const dropCopy = ({ at }: Spot, isSecond: boolean): Answer | void =>
    isSecond ? undefined : subjects.duplicate?.({ items, by: distance(load, hold, at, subjects.grid), hold, around });
  return {
    hint: isDragged ? undefined : howToPlace(flip, isCopied ? "each copy" : "it"),
    look: (pointer) => {
      const by: Vec2 = pointer ? distance(load, hold, pointer.at, subjects.grid) : [0, 0];
      const moved = (end: Vec2) => sum(heldAround(hold, around, end), by);
      return {
        carried: { what: lifted, isCopy: isCopied, by, hold, around },
        strokes: tethers.map(({ line, moves }) => ({
          ...line,
          from: moves[0] ? moved(line.from) : line.from,
          to: moves[1] ? moved(line.to) : line.to,
        })),
      };
    },
    press: isDragged ? undefined : isCopied ? dropCopy : drop,
    drop: isDragged ? drop : undefined,
    cancel: () => become(IDLE),
    keys: {
      r: () => become({ ...state, hold: turnedOn(hold) }),
      [flip.key]: () => become({ ...state, hold: flipped(hold) }),
      Escape: () => become(IDLE),
    },
  };
}

export const howToPlace = ({ key, label }: Flip, what = "it"): string =>
  `Click where ${what} goes. R turns it, ${key.toUpperCase()} ${label.toLowerCase()}s it.`;

/** Moves a load to where the pointer is. Nothing is sent when it stays where it was. */
export function putDown(load: Load, hold: Hold, pointer: Vec2, subjects: Subjects): Answer | void {
  const by = distance(load, hold, pointer, subjects.grid);
  if (isSamePlace(by, [0, 0]) && hold.degrees === 0 && !hold.mirrored) return;
  return subjects.move({ items: load.items, by, hold, around: load.around }, "Move");
}

/** How far a load has to move to follow the pointer, so that its anchor comes to lie on the grid. */
function distance(
  { from, anchor, around }: Pick<Load, "from" | "anchor" | "around">,
  hold: Hold,
  pointer: Vec2,
  grid: number,
): Vec2 {
  const held = heldAround(hold, around, anchor);
  return difference(snapped(from ? sum(held, difference(pointer, from)) : pointer, grid), held);
}
