import type { Board, Point, Project } from "../shared/contract";
import { pointsOf } from "../shared/flat/shapes";
import { refusal } from "./refusal";
import { componentsOn, footprintOf, layersOn, onBoard, onOtherSide, type Stand } from "./standing";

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
    return (footprintOf(project, footprint)?.pads ?? []).map(({ number, at, layers }, index) => {
      const use = pins[number];
      const own = layersOn(board, layers);
      return {
        owner,
        item: `pad:${owner}:${index}`,
        net: use?.type === "net" ? use.net : null,
        at: onBoard(stand, at),
        layers: stand.side === "front" ? own : own.map(onOtherSide),
      };
    });
  });

/** The net of what the picture of a board calls by this name. */
export function netOnBoard(project: Project, board: Board, name: string): string | null {
  const [type, id, owner, index] = name.split(":");
  const isMeant = (item: { id: string }) => item.id === id;
  switch (type) {
    case "pad": {
      if (id === "component") return padsOn(project, board).find((pad) => pad.item === name)?.net ?? null;
      const loose = board.loose.find((one) => one.id === owner);
      const pad = loose && footprintOf(project, loose.footprint)?.pads[Number(index)];
      return pad ? (loose.pads[pad.number] ?? null) : null;
    }
    case "track":
      return board.tracks.find(isMeant)?.net ?? null;
    case "via":
      return board.vias.find(isMeant)?.net ?? null;
    case "area": {
      const kind = board.areas.find(isMeant)?.kind;
      return kind?.type === "copper" ? kind.net : null;
    }
    case "drawing":
      return board.drawings.find(isMeant)?.net ?? null;
    default:
      return null;
  }
}
