import type { Board, Circuit, Component, Footprint, Pad, Placement, Point, Project, Size } from "../shared/contract";
import { rounded } from "./nets";

/** Where a footprint is on a board, and how it is turned. */
export type Stand = Pick<Placement, "at" | "angle" | "side">;

/** Something with a footprint and a place on a board, by the name it has in the picture. */
export interface Standing {
  name: string;
  owner: Pick<Component, "reference" | "value" | "fitted" | "presence"> & { fields?: Component["fields"] };
  stand: Stand;
  /** Missing when the project has lost it. */
  footprint: Footprint | undefined;
}

export const circuitOf = ({ circuits }: Project, board: Board): Circuit | undefined =>
  circuits.find(({ id }) => id === board.circuit);

/** Those components of the circuit that belong on the board. */
export const componentsOn = (project: Project, board: Board): Component[] =>
  (circuitOf(project, board)?.components ?? []).filter(({ presence }) => presence.on_board);

/** Those with a footprint and no place, R2 before R10. */
export const unplacedOn = (project: Project, board: Board): Component[] =>
  componentsOn(project, board)
    .filter(({ id, footprint }) => footprint !== null && !board.placements.some(({ component }) => component === id))
    .toSorted((a, b) => a.reference.localeCompare(b.reference, "en", { numeric: true }));

export const footprintOf = ({ footprints }: Project, id: string | null): Footprint | undefined =>
  footprints.find((footprint) => footprint.id === id);

export function standingOn(project: Project, board: Board): Standing[] {
  const components = componentsOn(project, board);
  const placed = board.placements.flatMap((stand): Standing[] => {
    const owner = components.find(({ id }) => id === stand.component);
    return owner ? [{ name: `component:${owner.id}`, owner, stand, footprint: footprintOf(project, owner.footprint) }] : [];
  });
  const loose = board.loose.map((one) => ({
    name: `loose:${one.id}`,
    owner: one,
    stand: one,
    footprint: footprintOf(project, one.footprint),
  }));
  return [...placed, ...loose];
}

/** Where a place of a footprint lies on the board. On the back, top and bottom change sides before it is turned. */
export function onBoard({ at, angle, side }: Stand, [x, y]: Point): Point {
  const [cos, sin] = [Math.cos((angle * Math.PI) / 180), Math.sin((angle * Math.PI) / 180)];
  const up = side === "back" ? -y : y;
  return [rounded(at[0] + x * cos - up * sin), rounded(at[1] + x * sin + up * cos)];
}

/** `F.Mask` becomes `B.Mask` and the other way around. */
export function onOtherSide(layer: string): string {
  if (layer.startsWith("F.")) return `B.${layer.slice(2)}`;
  return layer.startsWith("B.") ? `F.${layer.slice(2)}` : layer;
}

/** Layers by their own names, where `*.Cu` stands for all copper of the board and `*.Mask` for both sides. */
export function layersOn({ copper_layers }: Board, layers: string[]): string[] {
  const inner = Array.from({ length: copper_layers - 2 }, (_, index) => `In${index + 1}.Cu`);
  return layers.flatMap((layer) => {
    if (layer === "*.Cu") return ["F.Cu", ...inner, "B.Cu"];
    return layer.startsWith("*.") ? [`F.${layer.slice(2)}`, `B.${layer.slice(2)}`] : [layer];
  });
}

/** Width and height of a pad that is not turned. */
export const sizeOf = ({ shape }: Pad): Size => (shape.type === "circle" ? [shape.diameter, shape.diameter] : shape.size);

/** The corners of a pad as its footprint has them. */
export function cornersOf(pad: Pad): Point[] {
  const [width, height] = sizeOf(pad);
  const [x, y] = pad.offset;
  const turned: Stand = { at: pad.at, angle: pad.angle, side: "front" };
  return [-1, 1].flatMap((across) =>
    [-1, 1].map((up) => onBoard(turned, [x + (across * width) / 2, y + (up * height) / 2])),
  );
}
