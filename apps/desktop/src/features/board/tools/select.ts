import { flipped, turnedOn, UPRIGHT } from "../../../shared/flat/hold";
import {
  howToPlace,
  IDLE,
  type Selecting,
  selectingTool,
  type Subjects,
  type Wanted,
} from "../../../shared/flat/selecting";
import type { Answer, FlatTool, Spot } from "../../../shared/flat/tool";
import type { Vec2 } from "../../../shared/geometry/vector";
import { itemSelection } from "../../../shared/state/itemSelection";
import { isChanging } from "../../../shared/state/session";
import { conducts } from "../model/nets";
import { type ReshapeActions, type Reshaping, reshapingTool, type Shaped, withCorners } from "./reshape";

/** What the user wants to move, until the app has said where it lies. They can go on meanwhile. */
export interface Reaching extends Wanted {
  type: "reaching";
  /** Where it was dropped already. */
  end?: Vec2;
}

export type SelectingOnBoard = Selecting | Reaching | Reshaping;

type Become = (next: SelectingOnBoard) => void;

/** What can be done with things on a board besides what pages know as well. */
export interface BoardSubjects extends Subjects {
  reach: NonNullable<Subjects["reach"]>;
  flip: NonNullable<Subjects["flip"]>;
  /** Locks them, or unlocks them when all are locked. Missing when none of them can be locked. */
  toggleLock?: ((items: string[]) => Answer) | undefined;
  /** All copper that hangs together with these. Missing when none of them is a track or via. */
  connected?: ((items: string[]) => string[]) | undefined;
  /** Selects everything that has the same net as this. */
  showNetOf(item: string): void;
  /** Those among them that lie beside the board. */
  unplaced: string[];
  /** The area that is selected, if nothing else is. */
  shaped?: Shaped | undefined;
  corners: ReshapeActions;
}

/** Selects, moves, turns, flips, locks and removes, and changes the corners of areas. */
export function selectTool(state: SelectingOnBoard, become: Become, subjects: BoardSubjects): FlatTool {
  if (state.type === "reaching") return reachingTool(state, become, subjects.flip);
  if (state.type === "reshaping") return reshapingTool(state, () => become(IDLE), subjects.corners);
  const tool = selectingTool(state, become, subjects);
  if (state.type !== "idle") return tool;
  const idle = { ...tool, keys: { ...tool.keys, ...keysFor(subjects) } };
  return subjects.shaped ? withCorners(idle, subjects.shaped, become, subjects.corners) : idle;
}

function keysFor({ toggleLock, connected, unplaced, reach, showNetOf }: BoardSubjects): FlatTool["keys"] {
  const { selected } = itemSelection.get();
  return {
    n: (pointer) => {
      const item = selected.find(conducts) ?? pointer?.item;
      return item !== undefined && conducts(item) && showNetOf(item);
    },
    ...(toggleLock && { l: () => !isChanging() && toggleLock(selected) }),
    ...(connected && {
      u: () => itemSelection.set({ selected: [...new Set([...selected, ...connected(selected)])], sought: null, origin: null }),
    }),
    ...(unplaced.length > 0 && {
      t: () => reach({ items: unplaced, from: undefined, hold: UPRIGHT, isDragged: false }),
    }),
  };
}

function reachingTool(state: Reaching, become: Become, flip: BoardSubjects["flip"]): FlatTool {
  const { isDragged, inPlace, hold } = state;
  const drop = inPlace ? undefined : ({ at }: Spot) => become({ ...state, end: at });
  return {
    hint: isDragged || inPlace ? undefined : howToPlace(flip),
    look: () => ({}),
    press: isDragged ? undefined : drop,
    drop: isDragged ? drop : undefined,
    cancel: () => become(IDLE),
    keys: {
      r: () => become({ ...state, hold: turnedOn(hold) }),
      [flip.key]: () => become({ ...state, hold: flipped(hold) }),
      Escape: () => become(IDLE),
    },
  };
}
