import type {
  Board,
  Component,
  Footprint,
  FootprintId,
  LooseFootprint,
  Pad,
  Placement,
  Project,
} from "../../../shared/contract";
import { difference, sum } from "../../../shared/flat/grid";
import { turnedBy } from "../../../shared/flat/hold";
import { compareNames } from "../../../shared/flat/listing";
import type { Vec2 } from "../../../shared/geometry/vector";
import { componentsOn, footprintOf } from "./lookup";
import type { Footing } from "./stands";

/** Where a footprint stands on a board, and how. */
export type Stand = Pick<Placement, "at" | "angle" | "side">;

/** That of a component with a place, or one that belongs to no component. */
export interface Standing {
  item: string;
  /** Has the reference and the value. */
  of: Component | LooseFootprint;
  stand: Footing;
  /** Missing when the project has lost it. */
  footprint: Footprint | undefined;
}

/** What pads are called in the picture. They are counted from 0, because several can share a number. */
export const padName = (item: string, index: number): string => `pad:${item}:${index}`;

export function standingOn(project: Project, board: Board): Standing[] {
  const shapes = new Map<FootprintId, Footprint>(project.footprints.map((footprint) => [footprint.id, footprint]));
  const components = new Map(componentsOn(project, board).map((component) => [component.id, component]));
  return [
    ...board.placements.flatMap((stand) => {
      const component = components.get(stand.component);
      const footprint = component?.footprint ? shapes.get(component.footprint) : undefined;
      return component ? [{ item: `component:${component.id}`, of: component, stand, footprint }] : [];
    }),
    ...board.loose.map((stand) => ({
      item: `loose:${stand.id}`,
      of: stand,
      stand,
      footprint: shapes.get(stand.footprint),
    })),
  ];
}

/** Where a place of a footprint lies on the board. On the back, it is mirrored top to bottom before it is turned. */
export const onBoard = ({ at, angle, side }: Stand, [x, y]: Vec2): Vec2 =>
  sum(at, turnedBy([x, side === "front" ? y : -y], angle));

/** The other way around: where a place of the board lies as seen from the footprint. */
export function fromBoard({ at, angle, side }: Stand, place: Vec2): Vec2 {
  const [x, y] = turnedBy(difference(place, at), -angle);
  return [x, side === "front" ? y : -y];
}

export const turnedOver = (layer: string): string => layer.replace(/^[FB](?=\.)/, (side) => (side === "F" ? "B" : "F"));

/** The pads of a footprint, whether it stands anywhere or not. */
export const padsOf = (project: Project, footprint: FootprintId | null): Pad[] => footprintOf(project, footprint)?.pads ?? [];

/** What the picture calls all pads on a board and beside it. */
export function padNames(project: Project, board: Board): string[] {
  const all = [
    ...componentsOn(project, board).map(({ id, footprint }) => ({ item: `component:${id}`, footprint })),
    ...board.loose.map(({ id, footprint }) => ({ item: `loose:${id}`, footprint })),
  ];
  return all.flatMap(({ item, footprint }) => padsOf(project, footprint).map((_, index) => padName(item, index)));
}

/** Those pads that can have a net, by the name of the first with each number. */
export function numberedPads(project: Project, item: string, footprint: FootprintId | null) {
  const pads = new Map<string, string>();
  padsOf(project, footprint).forEach(({ number }, index) => {
    if (number && !pads.has(number)) pads.set(number, padName(item, index));
  });
  return [...pads].map(([number, name]) => ({ number, item: name })).toSorted((a, b) => compareNames(a.number, b.number));
}
