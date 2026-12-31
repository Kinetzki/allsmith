import type { Board, BoxedComponent, ComponentName, Footprint, Project } from "../shared/contract";
import { boxAround, boxCorners, grown } from "../shared/flat/box";
import type { Vec2 } from "../shared/geometry/vector";
import { figuresOf } from "./boardOutline";
import { type Hole, plate, type Solid } from "./solids";
import { cornersOf, onBoard, standingOn } from "./standing";

export type Color = [number, number, number, number];

/** The same colours as in the app. */
const PLATE: Color = [0.05, 0.24, 0.12, 1];
const SHAPE: Color = [0.18, 0.19, 0.21, 1];
const SIMPLE: Color = [0.15, 0.15, 0.15, 1];

/** In millimetres: from the plate to a component, how far one reaches beyond its pads, and how high unknown ones look. */
const GAP = 0.05;
const RIM = 0.3;
const GUESSED_HEIGHT = 1;
/** By the library. The app knows those of all that ship. */
const USUAL_HEIGHTS = new Map([
  ["Resistor_SMD", 0.5],
  ["Capacitor_SMD", 5.4],
  ["Connector_JST", 6],
]);
/** What is lower has no body. */
const LEAST_HEIGHT = 0.1;
/** The stand-in has no 3D shapes, so all of them are this high. */
const SHAPE_HEIGHT = 1.8;

export interface BoardBody {
  /** Behind the instance, as pictures call it. */
  name: string;
  solid: Solid;
  color: Color;
  /** Nothing for the plate itself. */
  component: ComponentName | null;
  /** Why it has no 3D shape of its own, if it has none. */
  box?: Pick<BoxedComponent, "reason" | "is_loading" | "is_height_known" | "usual_height" | "is_similar">;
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

const extentOf = (project: Project, board: Board) => figuresOf(board.outline, project)[0]?.extent;

/** Only round ones, and of those that lie above each other only the first: the plate is built in columns. */
function holesIn(project: Project, board: Board): Hole[] {
  const [, ...cutouts] = figuresOf(board.outline, project);
  const rounds = cutouts.flatMap(({ shapes }) =>
    shapes.flatMap((shape) => (shape.type === "circle" ? [{ at: shape.center, radius: shape.radius }] : [])),
  );
  return rounds
    .filter(({ at, radius }, index) => rounds.findIndex((other) => Math.abs(other.at[0] - at[0]) < other.radius + radius) === index)
    .map((round, index) => ({ feature: board.id, index, ...round }));
}

function componentsOf(project: Project, board: Board, loading: ReadonlySet<string>): BoardBody[] {
  return standingOn(project, board).flatMap(({ name, owner, stand, footprint }): BoardBody[] => {
    const corners = footprint ? outlineOf(footprint).map((corner) => onBoard(stand, corner)) : [];
    if (!footprint || corners.length === 0 || !owner.fitted) return [];
    const box = boxOf(footprint, loading);
    const isListed = owner.presence.in_bill || owner.presence.in_placement;
    const isComponent = knownHeight(footprint) !== undefined || (isListed && footprint.height === null);
    if (footprint.models.length === 0 && !isComponent) return [];
    const height = box ? (knownHeight(footprint) ?? box.usual_height ?? GUESSED_HEIGHT) : SHAPE_HEIGHT;
    const bottom = stand.side === "front" ? board.thickness + GAP : -GAP - height;
    const color = box && !box.is_similar ? SIMPLE : SHAPE;
    const component = { item: name, reference: owner.reference };
    const solid = raised(plate(name, corners, height, []), bottom);
    return [{ name: `${name}:0`, solid, color, component, ...(box ? { box } : {}) }];
  });
}

const knownHeight = ({ height }: Footprint): number | undefined =>
  height !== null && height >= LEAST_HEIGHT ? height : undefined;

/** Why the components with this footprint have a simple body. */
function boxOf(footprint: Footprint, loading: ReadonlySet<string>): BoardBody["box"] {
  const is_height_known = knownHeight(footprint) !== undefined;
  const usual_height = is_height_known ? null : (USUAL_HEIGHTS.get(footprint.source?.split(":")[0] ?? "") ?? null);
  const heights = { is_height_known, usual_height, is_similar: false };
  if (footprint.models.length === 0) return { reason: "its footprint has no 3D shape", is_loading: false, ...heights };
  if (loading.has(footprint.id)) return { reason: "its 3D shape is still loading", is_loading: true, ...heights };
  if (is_height_known || !footprint.models.some(({ origin }) => origin?.type === "similar")) return undefined;
  const reason = "the 3D shape of a similar part stands in for it";
  return { reason, is_loading: false, is_height_known, usual_height: SHAPE_HEIGHT, is_similar: true };
}

function outlineOf({ pads }: Footprint): Vec2[] {
  const extent = boxAround(pads.flatMap(cornersOf));
  return extent ? boxCorners(grown(extent, RIM)) : [];
}

function raised({ topology, positions, edgePoints, ...rest }: Solid, by: number): Solid {
  const raise = (coordinates: number[]) => coordinates.map((value, index) => (index % 3 === 2 ? value + by : value));
  const { center, bounds_min: low, bounds_max: high } = topology;
  const bounds = { bounds_min: [low[0], low[1], low[2] + by], bounds_max: [high[0], high[1], high[2] + by] } as const;
  return {
    ...rest,
    topology: { ...topology, center: [center[0], center[1], center[2] + by], bounds_min: [...bounds.bounds_min], bounds_max: [...bounds.bounds_max] },
    positions: raise(positions),
    edgePoints: raise(edgePoints),
  };
}
