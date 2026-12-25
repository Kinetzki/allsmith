import { edgeOf } from "../features/board/model/edge";
import { itemOf } from "../features/board/model/items";
import { cornersOf } from "../features/board/model/pads";
import { inOwnShapes } from "../features/board/model/sketchEdge";
import { onBoard, standingOn } from "../features/board/model/standing";
import type { Board, BoxedComponent, ComponentName, Footprint, Project } from "../shared/contract";
import { boxAround, boxCorners, grown } from "../shared/flat/box";
import type { Vec2 } from "../shared/geometry/vector";
import { partStateOf } from "./partState";
import { type Hole, plate, type Solid } from "./solids";

export type Color = [number, number, number, number];

/** The same colours as in the app. */
const PLATE: Color = [0.05, 0.24, 0.12, 1];
const SHAPE: Color = [0.18, 0.19, 0.21, 1];
const BOX: Color = [0.48, 0.55, 0.72, 1];
const GUESS: Color = [0.85, 0.45, 0.1, 1];

/** In millimetres: from the plate to a component, how far one reaches beyond its pads, and how high unknown ones look. */
const GAP = 0.05;
const RIM = 0.3;
const GUESSED_HEIGHT = 1;
/** Less is no height: nothing stands there. */
const LEAST_HEIGHT = 0.01;
/** The stand-in has no 3D shapes, so all of them are this high. */
const SHAPE_HEIGHT = 1.8;

export interface BoardBody {
  /** Behind the instance, as pictures call it. */
  name: string;
  solid: Solid;
  color: Color;
  /** Nothing for the plate itself. */
  component: ComponentName | null;
  /** Why it is a box, if it is one. */
  box?: Pick<BoxedComponent, "reason" | "is_loading" | "is_height_known">;
}

/** Why a board has no body. */
export function obstacleOf(project: Project, board: Board): string | undefined {
  if (extentOf(project, board)) return undefined;
  const isSketchGone = board.outline.type === "sketch";
  return `the board has no outline: ${isSketchGone ? "its sketch was deleted" : "none has been drawn yet"}`;
}

/** The plate and what stands on it. `loading` are the footprints whose 3D shapes are not read yet. */
export function bodiesOfBoard(project: Project, board: Board, loading: ReadonlySet<string>): BoardBody[] {
  const extent = extentOf(project, board);
  if (!extent) return [];
  const name = `${board.id}:0`;
  const solid = plate(board.id, boxCorners(extent), board.thickness, holesIn(project, board));
  return [{ name, solid, color: PLATE, component: null }, ...componentsOf(project, board, loading)];
}

const edgeIn = (project: Project, board: Board) => {
  const parts = Object.fromEntries(project.parts.map((part) => [part.id, partStateOf(part, new Map())]));
  return edgeOf(inOwnShapes(board.outline, { project, parts }));
};

const extentOf = (project: Project, board: Board) => edgeIn(project, board)?.extent;

/** Only round ones, and of those that lie above each other only the first: the plate is built in columns. */
function holesIn(project: Project, board: Board): Hole[] {
  const rounds = (edgeIn(project, board)?.cutouts ?? []).flatMap(({ shapes }) =>
    shapes.flatMap((shape) => (shape.type === "circle" ? [{ at: shape.center, radius: shape.radius }] : [])),
  );
  return rounds
    .filter(({ at, radius }, index) => rounds.findIndex((other) => Math.abs(other.at[0] - at[0]) < other.radius + radius) === index)
    .map((round, index) => ({ feature: board.id, index, ...round }));
}

function componentsOf(project: Project, board: Board, loading: ReadonlySet<string>): BoardBody[] {
  return standingOn(project, board).flatMap(({ item, stand, footprint }): BoardBody[] => {
    const corners = footprint ? outlineOf(footprint).map((corner) => onBoard(stand, corner)) : [];
    const user = userOf(project, board, item);
    if (!footprint || corners.length === 0 || !user?.fitted) return [];
    const box = boxOf(footprint, loading);
    const isListed = user.presence.in_bill || user.presence.in_placement;
    const isComponent = knownHeight(footprint) !== undefined || (isListed && footprint.height === null);
    if (footprint.models.length === 0 && !isComponent) return [];
    const height = box ? (knownHeight(footprint) ?? GUESSED_HEIGHT) : SHAPE_HEIGHT;
    const bottom = stand.side === "front" ? board.thickness + GAP : -GAP - height;
    const color = !box ? SHAPE : box.is_height_known ? BOX : GUESS;
    const component = { item, reference: user.reference };
    const solid = raised(plate(item, corners, height, []), bottom);
    return [{ name: `${item}:0`, solid, color, component, ...(box ? { box } : {}) }];
  });
}

function userOf(project: Project, board: Board, name: string) {
  const item = itemOf(project, board, name);
  if (item?.type === "component") return item.component;
  return item?.type === "loose" ? item.loose : undefined;
}

const knownHeight = ({ height }: Footprint): number | undefined =>
  height !== null && height >= LEAST_HEIGHT ? height : undefined;

/** Why a box stands in for the components with this footprint. */
function boxOf(footprint: Footprint, loading: ReadonlySet<string>): BoardBody["box"] {
  const is_height_known = knownHeight(footprint) !== undefined;
  if (footprint.models.length === 0) return { reason: "its footprint has no 3D shape", is_loading: false, is_height_known };
  return loading.has(footprint.id) ? { reason: "its 3D shape is still loading", is_loading: true, is_height_known } : undefined;
}

function outlineOf({ pads }: Footprint): Vec2[] {
  const extent = boxAround(pads.flatMap(cornersOf));
  return extent ? boxCorners(grown(extent, RIM)) : [];
}

function raised({ topology, positions, edgePoints, ...rest }: Solid, by: number): Solid {
  const raise = (coordinates: number[]) => coordinates.map((value, index) => (index % 3 === 2 ? value + by : value));
  const [low, high] = [topology.bounds_min, topology.bounds_max];
  const bounds = { bounds_min: [low[0], low[1], low[2] + by], bounds_max: [high[0], high[1], high[2] + by] } as const;
  return {
    ...rest,
    topology: { ...topology, bounds_min: [...bounds.bounds_min], bounds_max: [...bounds.bounds_max] },
    positions: raise(positions),
    edgePoints: raise(edgePoints),
  };
}
