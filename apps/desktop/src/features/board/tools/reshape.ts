import { snapped } from "../../../shared/flat/grid";
import { aimAt } from "../../../shared/flat/marks";
import type { Answer, Color, FlatTool, Spot } from "../../../shared/flat/tool";
import { distance2, middle2, type Vec2 } from "../../../shared/geometry/vector";
import { isChanging } from "../../../shared/state/session";
import { warnOfCrossing } from "../model/crossing";

/** So near to a corner, in pixels, the pointer takes hold of it. */
const REACH = 8;
/** On a shorter side, in pixels, the middle would be too near to the corners. */
const LEAST_SIDE = 40;
const FEWEST = 3;
const HINT =
  "Drag a corner to move it, or the middle of a side to add one. Delete removes the corner under the pointer.";

/** They have to be seen on copper of any colour. */
const CORNER: Color = [255, 255, 255, 255];
const MIDDLE: Color = [255, 255, 255, 120];

/** An area whose corners can be taken hold of. The first ring is its outline, the others are cut out of it. */
export interface Shaped {
  item: string;
  rings: Vec2[][];
  isCopper: boolean;
}

/** A corner of an area, or the middle of a side, which can become one. */
export interface Corner {
  item: string;
  ring: number;
  /** What the ring looked like when the user took hold of it. */
  before: Vec2[];
  /** Its place in the ring, or that which a new one gets. */
  index: number;
  isNew: boolean;
  /** Whether a part would stay empty if the ring crossed itself. */
  isFilled: boolean;
}

export interface Reshaping extends Corner {
  type: "reshaping";
}

export interface ReshapeActions {
  /** Distance of the points on which corners lie, in millimetres. */
  grid: number;
  change(corner: Corner, corners: Vec2[], label: string): Answer | void;
  /** Tells the user why nothing is done. */
  refuse(why: string): void;
}

/** Offers the corners of the selected area besides what else can be done with it. */
export function withCorners(
  tool: FlatTool,
  shaped: Shaped,
  become: (next: Reshaping) => void,
  actions: ReshapeActions,
): FlatTool {
  const { rings, isCopper } = shaped;
  const warning = isCopper ? warnOfCrossing(rings[0] ?? []) : undefined;
  const cornerAt = (pointer: Spot) => nearest(handlesOf(shaped, pointer.perPixel), pointer);
  return {
    ...tool,
    hint: warning ?? HINT,
    look: (pointer) => {
      const look = tool.look(pointer);
      if (!pointer) return look;
      const { perPixel } = pointer;
      const held = cornerAt(pointer);
      const aim = handlesOf(shaped, perPixel).flatMap(({ at, isNew, ring, index }) => {
        const isHeld = held?.ring === ring && held.index === index && held.isNew === isNew;
        return aimAt(at, isHeld ? 1.5 * perPixel : perPixel, isNew ? MIDDLE : CORNER);
      });
      return { ...look, aim, hovered: held ? undefined : look.hovered };
    },
    grab: (pointer) => {
      const held = cornerAt(pointer);
      if (!held) return tool.grab?.(pointer);
      // The corners would be those from before the change that is still on its way.
      if (!isChanging()) become({ type: "reshaping", ...held });
    },
    keys: {
      ...tool.keys,
      Delete: (pointer) => {
        const held = pointer && cornerAt(pointer);
        if (!held || held.isNew) return tool.keys?.Delete?.(pointer) ?? false;
        return isChanging() ? false : removeCorner(held, actions);
      },
    },
  };
}

/** Moves a corner with the pointer until the button is let go. */
export function reshapingTool(corner: Reshaping, leave: () => void, actions: ReshapeActions): FlatTool {
  const { before, index, isNew } = corner;
  const placeOf = ({ at }: Spot) => snapped(at, actions.grid);
  return {
    look: (pointer) => {
      if (!pointer) return {};
      const place = placeOf(pointer);
      const corners = withCorner(corner, place);
      const [last, next] = [corners.at(index - 1) ?? place, corners[(index + 1) % corners.length] ?? place];
      return {
        strokes: [last, next].map((other) => ({ from: other, to: place, width: 0, color: CORNER })),
        aim: aimAt(place, pointer.perPixel, CORNER),
        hint: corner.isFilled ? warnOfCrossing(corners) : undefined,
      };
    },
    drop: (pointer) => {
      leave();
      const place = placeOf(pointer);
      const old = before[index];
      if (!isNew && old && distance2(old, place) === 0) return;
      return actions.change(corner, withCorner(corner, place), isNew ? "Add corner" : "Move corner");
    },
    cancel: leave,
    keys: {
      Escape: leave,
      Delete: () => {
        leave();
        return isNew ? undefined : removeCorner(corner, actions);
      },
    },
  };
}

const withCorner = ({ before, index, isNew }: Corner, place: Vec2): Vec2[] =>
  before.toSpliced(index, isNew ? 0 : 1, place);

function removeCorner(corner: Corner, { change, refuse }: ReshapeActions): Answer | void {
  if (corner.before.length <= FEWEST) return refuse("An area keeps at least three corners.");
  return change(corner, corner.before.toSpliced(corner.index, 1), "Remove corner");
}

interface Handle extends Corner {
  at: Vec2;
}

const handlesOf = ({ item, rings, isCopper }: Shaped, perPixel: number): Handle[] =>
  rings.flatMap((before, ring) =>
    before.flatMap((at, index) => {
      const corner: Handle = { item, ring, before, index, isNew: false, isFilled: isCopper && ring === 0, at };
      const next = before[(index + 1) % before.length] ?? at;
      if (distance2(at, next) < LEAST_SIDE * perPixel) return corner;
      return [corner, { ...corner, index: index + 1, isNew: true, at: middle2(at, next) }];
    }),
  );

function nearest(handles: Handle[], { at, perPixel }: Spot): Corner | undefined {
  let [found, least]: [Corner | undefined, number] = [undefined, REACH * perPixel];
  for (const { at: place, ...corner } of handles) {
    const away = distance2(place, at);
    if (away <= least) [found, least] = [corner, away];
  }
  return found;
}
