import type {
  Assembly,
  BoxedComponent,
  Interference,
  InterferenceReport,
  Project,
  ShownModel,
  TooClose,
  Transform,
} from "../shared/contract";
import { add, subtract, type Vec3 } from "../shared/geometry/vector";
import { boardAt, partAt } from "../shared/model/members";
import { bodiesOfBoard, type BoardBody, obstacleOf } from "./boardBodies";
import { find } from "./lists";
import { paintOf, solidsOf } from "./solids";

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
    if (!part) return [];
    return solidsOf(part).map((solid) => {
      const { feature, index } = solid.topology.body;
      return { name: `${feature}:${index}`, solid, component: null, instance, placement, ...paintOf(part) };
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

/** In millimetres. What is closer than this touches. */
const TOUCHING = 0.001;

/** Which boxes around the bodies lie in each other or come too close. Turned instances are taken as if they were not. */
export function interferenceIn(project: Project, assembly: Assembly, loading: Loading, gap: number): InterferenceReport {
  const bodies = bodiesIn(project, assembly, loading).filter(({ box }) => !box || box.is_height_known || box.is_similar);
  const [overlaps, too_close]: [Interference[], TooClose[]] = [[], []];
  bodies.forEach((a, index) => {
    for (const b of bodies.slice(index + 1)) {
      if (a.instance === b.instance) continue;
      const both = { a: a.instance, a_component: a.component, b: b.instance, b_component: b.component };
      const [volume, space] = [sharedVolume(a, b), spaceBetween(a, b)];
      if (volume > 0) overlaps.push({ ...both, volume });
      else if (space.distance >= TOUCHING && space.distance < gap) too_close.push({ ...both, ...space });
    }
  });
  const boxes = boxesIn(project, assembly, loading);
  return {
    overlaps,
    too_close: too_close.sort((one, other) => one.distance - other.distance),
    unknown_heights: boxes.filter((box) => !box.is_height_known && !box.is_similar),
    uncertain_heights: boxes.filter(({ is_similar }) => is_similar),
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

function spaceBetween(a: PlacedBody, b: PlacedBody): Pick<TooClose, "distance" | "points"> {
  const [first, second] = [boundsOf(a), boundsOf(b)];
  const points: TooClose["points"] = [closestTo(second, first), closestTo(first, second)];
  return { distance: Math.hypot(...subtract(points[1], points[0])), points };
}

/** The point of a box that is closest to the other one, in the middle of what they face each other with. */
function closestTo(other: Bounds, box: Bounds): Vec3 {
  const along = (axis: 0 | 1 | 2) => {
    const [from, to] = [Math.max(box.min[axis], other.min[axis]), Math.min(box.max[axis], other.max[axis])];
    return from <= to ? (from + to) / 2 : Math.min(Math.max(from, box.min[axis]), box.max[axis]);
  };
  return [along(0), along(1), along(2)];
}

interface Bounds {
  min: Vec3;
  max: Vec3;
}

const boundsOf = ({ solid, placement: { translation } }: PlacedBody): Bounds => ({
  min: add(solid.topology.bounds_min, translation),
  max: add(solid.topology.bounds_max, translation),
});
