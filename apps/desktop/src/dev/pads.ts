import { layersIn } from "../features/board/layers/stack";
import { itemOf } from "../features/board/model/items";
import { componentsOn } from "../features/board/model/lookup";
import { onBoard, padName, padsOf, type Stand, turnedOver } from "../features/board/model/standing";
import type { Board, Point, Project } from "../shared/contract";
import { pointsOf } from "../shared/flat/shapes";
import { refusal } from "./refusal";

/** From the board to the components that lie beside it, and from one of them to the next. */
const BESIDE = 5;

/** One without a place lies in a column to the right of the board. */
export function standOf(project: Project, board: Board, id: string): Stand {
  const isPlaced = (component: string) => board.placements.some((placement) => placement.component === component);
  const placement = board.placements.find(({ component }) => component === id);
  if (placement) return placement;
  const index = componentsOn(project, board).filter((component) => !isPlaced(component.id)).findIndex((one) => one.id === id);
  if (index < 0) throw refusal("NOT_FOUND", `\`component:${id}\` is not on this board`);
  const corners = board.outline.type === "own" ? board.outline.shapes.flatMap(pointsOf) : [];
  const [right, top] = [Math.max(0, ...corners.map(([x]) => x)), Math.max(0, ...corners.map(([, y]) => y))];
  return { at: [right + BESIDE, top - index * BESIDE], angle: 0, side: "front" };
}

/** A pad where it lies on the board, or beside it. */
export interface ConnectedPad {
  owner: string;
  item: string;
  /** By the name at its pin. Drawn wires are not followed. */
  net: string | null;
  at: Point;
  layers: string[];
}

export const padsOn = (project: Project, board: Board): ConnectedPad[] =>
  componentsOn(project, board).flatMap(({ id, pins, footprint }) => {
    const [stand, owner] = [standOf(project, board, id), `component:${id}`];
    return padsOf(project, footprint).map(({ number, at, layers }, index) => {
      const use = pins[number];
      const own = layersIn(layers, board);
      return {
        owner,
        item: padName(owner, index),
        net: use?.type === "net" ? use.net : null,
        at: onBoard(stand, at),
        layers: stand.side === "front" ? own : own.map(turnedOver),
      };
    });
  });

/** The net of what the picture of a board calls by this name. */
export function netOnBoard(project: Project, board: Board, name: string): string | null {
  const item = itemOf(project, board, name);
  switch (item?.type) {
    case "pad":
      return padsOn(project, board).find((pad) => pad.item === name)?.net ?? null;
    case "loose_pad":
      return item.loose.pads[item.pad.number] ?? null;
    case "track":
      return item.track.net;
    case "via":
      return item.via.net;
    case "area":
      return item.area.kind.type === "copper" ? item.area.kind.net : null;
    case "drawing":
      return item.drawing.net;
    default:
      return null;
  }
}
