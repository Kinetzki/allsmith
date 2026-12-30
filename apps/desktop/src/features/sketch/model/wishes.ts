import type { DisplayUnits, SketchPlace, SketchTool } from "../../../shared/contract";
import type { IconName } from "../../../shared/icons/paths";
import { chainAt } from "./chains";
import type { Draft } from "./drafting";
import { isSamePlace, levelled } from "./drawing";
import type { Figure } from "./figure";
import type { Anchor } from "./snapping";

/** What the app does with a sketch as one change. */
export type Wish = SketchTool;
export type WishTool = Wish["type"];

export const WISH_TOOLS: { tool: WishTool; label: string; icon: IconName; key: string }[] = [
  { tool: "slot", label: "Slot", icon: "slot", key: "U" },
  { tool: "polygon", label: "Polygon", icon: "polygon", key: "G" },
  { tool: "offset", label: "Offset curves", icon: "offset", key: "O" },
  { tool: "mirror", label: "Mirror", icon: "mirror", key: "M" },
  { tool: "round_corner", label: "Round corner", icon: "fillet", key: "F" },
  { tool: "bevel_corner", label: "Bevel corner", icon: "chamfer", key: "B" },
  { tool: "trim", label: "Trim", icon: "trim", key: "T" },
];

/** One for each click. */
export const WISH_HINTS: Record<WishTool, string[]> = {
  slot: ["Click the centre of one end.", "Click the centre of the other end."],
  polygon: ["Click its centre."],
  offset: ["Click an outline, or a chain of curves."],
  mirror: ["Click the line at which to mirror what is selected."],
  round_corner: ["Click the corner to round."],
  bevel_corner: ["Click the corner to bevel."],
  trim: ["Click the piece of a curve that should go."],
};

export const isWishTool = (tool: string): tool is WishTool => tool in WISH_HINTS;

/** Whether the tool works on a curve wherever it is clicked. The others stick to points. */
export const takesCurves = (tool: WishTool): boolean => tool === "trim" || tool === "offset" || tool === "mirror";

/** What the tools have to be told besides a place. A number is missing while what was typed cannot be used. */
export interface ToolOptions {
  width: number | undefined;
  sides: number | undefined;
  across: number | undefined;
  /** In degrees, from where one side lies level on top. */
  turn: number | undefined;
  radius: number | undefined;
  size: number | undefined;
  distance: number | undefined;
  isOtherSide: boolean;
  isWall: boolean;
}

/** What the user chose, and usual values for the rest. */
export function optionsIn(units: DisplayUnits, chosen: Partial<ToolOptions>): ToolOptions {
  const length = (mm: number, inches: number) => (units === "inches" ? inches * 25.4 : mm);
  return {
    width: length(5, 0.25),
    sides: 6,
    across: length(10, 0.5),
    turn: 0,
    radius: length(2, 0.1),
    size: length(1, 0.05),
    distance: length(2, 0.1),
    isOtherSide: false,
    isWall: false,
    ...chosen,
  };
}

interface Situation {
  draft: Draft;
  figure: Figure;
  selected: string[];
  construction: boolean;
  options: ToolOptions;
}

type Naming = (anchor: Anchor) => SketchPlace;

const pointOrPlace: Naming = ({ at, snap }) => (snap?.type === "point" ? snap.id : at);

/**
 * What a click at this place asks the app for. Nothing as long as it hits nothing of use, or a number is missing.
 * `name` says how a shape is to be told what it goes around.
 */
export function wishAt(tool: WishTool, at: Anchor, situation: Situation, name = pointOrPlace): Wish | undefined {
  const { draft, figure, selected, construction, options } = situation;
  const point = at.snap?.type === "point" ? at.snap.id : undefined;
  const curve = at.snap?.type === "curve" ? at.snap.id : undefined;
  switch (tool) {
    case "slot": {
      const [from] = draft.anchors;
      const { width } = options;
      if (!from || width === undefined || isSamePlace(from, at)) return undefined;
      return { type: tool, from: name(from), to: name(levelled(from.at, at)), width, construction };
    }
    case "polygon": {
      const { sides, across, turn } = options;
      if (sides === undefined || across === undefined || turn === undefined) return undefined;
      return { type: tool, center: name(at), sides, across, angle: (90 + turn) % 360, construction };
    }
    case "round_corner":
    case "bevel_corner": {
      const size = tool === "round_corner" ? options.radius : options.size;
      if (point === undefined || size === undefined || !isCorner(figure, point)) return undefined;
      return tool === "round_corner" ? { type: tool, point, radius: size } : { type: tool, point, size };
    }
    case "trim":
      return curve === undefined ? undefined : { type: tool, curve, at: at.at };
    case "offset": {
      if (curve === undefined || options.distance === undefined) return undefined;
      const { curves, isClosed } = chainAt(figure, curve);
      const distance = options.isOtherSide ? -options.distance : options.distance;
      return { type: tool, curves, distance, closed: options.isWall && !isClosed };
    }
    case "mirror": {
      const entities = selected.filter((id) => id !== curve && figure.byId.has(id));
      if (curve === undefined || figure.byId.get(curve)?.type !== "line" || entities.length === 0) return undefined;
      return { type: tool, entities, line: curve };
    }
  }
}

/** A corner that was cut off keeps its point, in which nothing ends any more. */
const isCorner = ({ shapes }: Figure, point: string): boolean =>
  shapes.some((shape) =>
    shape.type === "line" ? shape.start === point || shape.end === point : shape.type === "arc" && shape.ends.includes(point),
  );
