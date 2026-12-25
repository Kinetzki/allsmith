import type { Board, Pad, PadShape, Project } from "../../../shared/contract";
import { difference, sum } from "../../../shared/flat/grid";
import { turnedBy } from "../../../shared/flat/hold";
import type { Vec2 } from "../../../shared/geometry/vector";
import { layersIn } from "../layers/stack";
import { fromBoard, padName, type Standing, standingOn, turnedOver } from "./standing";

/** A pad on the board, with the layers on which it has copper or an opening there. */
export interface StandingPad {
  item: string;
  layers: string[];
  /** Whether a place of the board lies on it. */
  covers(place: Vec2): boolean;
}

/** All pads of footprints that have a place. */
export const padsOn = (project: Project, board: Board): StandingPad[] =>
  standingOn(project, board).flatMap((standing) => padsAt(standing, board));

const padsAt = ({ item, stand, footprint }: Standing, board: Board): StandingPad[] =>
  (footprint?.pads ?? []).map((pad, index) => {
    const layers = layersIn(pad.layers, board);
    return {
      item: padName(item, index),
      layers: stand.side === "front" ? layers : layers.map(turnedOver),
      covers: (place) => isOnPad(pad, fromBoard(stand, place)),
    };
  });

/** Taken as a rectangle, which only makes a difference at the corners. */
function isOnPad({ at, angle, offset, shape }: Pad, place: Vec2): boolean {
  const [x, y] = difference(turnedBy(difference(place, at), -angle), offset);
  const [across, along] = reachOf(shape);
  return Math.abs(x) <= across && Math.abs(y) <= along;
}

/** The corners of a pad as the footprint has them. */
export function cornersOf({ at, angle, offset, shape }: Pad): Vec2[] {
  const [x, y] = reachOf(shape);
  const corners: Vec2[] = [
    [-x, -y],
    [x, -y],
    [x, y],
    [-x, y],
  ];
  return corners.map((corner) => sum(at, turnedBy(sum(offset, corner), angle)));
}

/** From the middle to the sides. */
function reachOf(shape: PadShape): Vec2 {
  if (shape.type === "circle") return [shape.diameter / 2, shape.diameter / 2];
  return [shape.size[0] / 2, shape.size[1] / 2];
}
