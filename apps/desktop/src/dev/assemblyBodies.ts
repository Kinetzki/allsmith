import type {
  Assembly,
  BoxedComponent,
  Interference,
  InterferenceReport,
  Project,
  ShownModel,
  Transform,
} from "../shared/contract";
import type { Vec3 } from "../shared/geometry/vector";
import { boardAt, partAt } from "../shared/model/members";
import { bodiesOfBoard, type BoardBody, obstacleOf } from "./boardBodies";
import { find } from "./lists";
import { solidsOf } from "./solids";

type Loading = ReadonlySet<string>;

export interface PlacedBody extends Pick<BoardBody, "name" | "solid" | "component" | "box"> {
  instance: string;
  placement: Transform;
  color?: BoardBody["color"];
}

/** Everything in an assembly that can be seen. */
export const bodiesIn = (project: Project, { instances }: Assembly, loading: Loading): PlacedBody[] =>
  instances.flatMap((member): PlacedBody[] => {
    const { id: instance, placement } = member;
    const [part, board] = [partAt(project, member), boardAt(project, member)];
    if (board) return bodiesOfBoard(project, board, loading).map((body) => ({ ...body, instance, placement }));
    return (part ? solidsOf(part) : []).map((solid) => {
      const { feature, index } = solid.topology.body;
      return { name: `${feature}:${index}`, solid, component: null, instance, placement };
    });
  });

/** In millimetres, between one instance and the next one. */
const APART = 30;

/** One above the other, as they are listed. The app itself looks at how they lie on each other. */
export const wayOf = ({ instances }: Assembly, instance: string): Vec3 => [
  0,
  0,
  instances.findIndex(({ id }) => id === instance) * APART,
];

/** Why boards in an assembly have no body, by the instance. */
export const obstaclesIn = (project: Project, { instances }: Assembly): Record<string, string> =>
  Object.fromEntries(
    instances.flatMap((member) => {
      const board = boardAt(project, member);
      const obstacle = board && obstacleOf(project, board);
      return obstacle ? [[member.id, obstacle]] : [];
    }),
  );

export const boxesIn = (project: Project, assembly: Assembly, loading: Loading): BoxedComponent[] =>
  bodiesIn(project, assembly, loading).flatMap(({ instance, component, box }) =>
    component && box ? [{ instance, component, ...box }] : [],
  );

/** The same for whatever the 3D view can show. Only a board by itself stands nowhere. */
export function boxesOf(project: Project, model: ShownModel, loading: Loading): BoxedComponent[] {
  if (model.type === "part") return [];
  if (model.type === "assembly") return boxesIn(project, find(project.assemblies, model.id), loading);
  return bodiesOfBoard(project, find(project.boards, model.id), loading).flatMap(({ component, box }) =>
    component && box ? [{ instance: null, component, ...box }] : [],
  );
}

/** Which boxes around the bodies lie in each other. Turned instances are taken as if they were not. */
export function interferenceIn(project: Project, assembly: Assembly, loading: Loading): InterferenceReport {
  const bodies = bodiesIn(project, assembly, loading).filter(({ box }) => box?.is_height_known !== false);
  const overlaps = bodies.flatMap((a, index) =>
    bodies.slice(index + 1).flatMap((b): Interference[] => {
      const volume = a.instance === b.instance ? 0 : sharedVolume(a, b);
      if (volume === 0) return [];
      return [{ a: a.instance, a_component: a.component, b: b.instance, b_component: b.component, volume }];
    }),
  );
  const boxes = boxesIn(project, assembly, loading);
  return {
    overlaps,
    unknown_heights: boxes.filter((box) => !box.is_height_known),
    boxes: standInsIn(boxes),
    without_body: obstaclesIn(project, assembly),
  };
}

/** Those with a known height whose 3D shape exists but is not there. */
export const standInsIn = (boxes: BoxedComponent[]): BoxedComponent[] =>
  boxes.filter(({ is_height_known, reason }) => is_height_known && reason !== "its footprint has no 3D shape");

function sharedVolume(a: PlacedBody, b: PlacedBody): number {
  const [first, second] = [boundsOf(a), boundsOf(b)];
  const sides = [0, 1, 2].map((axis) => {
    const from = Math.max(first.min[axis] ?? 0, second.min[axis] ?? 0);
    const to = Math.min(first.max[axis] ?? 0, second.max[axis] ?? 0);
    return Math.max(0, to - from);
  });
  return sides.reduce((volume, side) => volume * side, 1);
}

function boundsOf({ solid, placement: { translation } }: PlacedBody) {
  const moved = (corner: Vec3) => corner.map((value, axis) => value + (translation[axis] ?? 0));
  return { min: moved(solid.topology.bounds_min), max: moved(solid.topology.bounds_max) };
}
