import type {
  AssemblyState,
  DimensionTarget,
  EdgeInfo,
  InstanceId,
  ModelRef,
  PartId,
  Project,
  Topology,
  Transform,
  ViewAxes,
} from "../../../shared/contract";
import { add, cross, dot, scale, subtract, type Vec2, type Vec3 } from "../../../shared/geometry/vector";
import { projectPoint, towardViewer } from "./axes";
import type { CutPlane } from "./subjects";

/** An edge of the model as a view shows it, before scaling to the paper. */
export interface ViewEdge {
  target: DimensionTarget;
  curve: "line" | "circle";
  /** In model space. The axis for a circle. */
  direction: Vec3;
  isClosed: boolean;
  points: Vec2[];
  /** How far the edge is towards the viewer. */
  depth: number;
}

interface ShownPart {
  instance: InstanceId | null;
  part: PartId;
  placement: Transform | undefined;
}

export function shownParts(model: ModelRef, project: Project, state: AssemblyState | undefined): ShownPart[] {
  if (model.type === "part") return [{ instance: null, part: model.id, placement: undefined }];
  const assembly = project.assemblies.find(({ id }) => id === model.id);
  return (assembly?.instances ?? []).flatMap(({ id, part }) => {
    const placement = state?.placements[id];
    return placement ? [{ instance: id, part, placement }] : [];
  });
}

interface Shown {
  axes: ViewAxes;
  section: CutPlane | undefined;
  parts: ShownPart[];
  topologies: Record<PartId, Topology>;
}

/** The straight and round edges that a view shows. Other curves cannot carry a dimension. */
export function viewEdges({ axes, section, parts, topologies }: Shown): ViewEdge[] {
  const towards = towardViewer(axes);
  return parts.flatMap(({ instance, part, placement }) =>
    (topologies[part]?.bodies ?? []).flatMap(({ edges }) =>
      edges.flatMap((edge) => {
        const { curve, reference } = edge;
        if (curve === "other") return [];
        const space = curvePoints(edge).map((point) => (placement ? place(placement, point) : point));
        if (section && space.every((point) => isCutAway(point, section))) return [];
        return [
          {
            target: { instance, shape: reference },
            curve,
            direction: placement ? rotate(placement, edge.direction) : edge.direction,
            isClosed: curve === "circle" && isFullCircle(edge),
            points: space.map((point) => projectPoint(axes, point)),
            depth: Math.max(...space.map((point) => dot(point, towards))),
          },
        ];
      }),
    ),
  );
}

const isCutAway = (point: Vec3, { origin, normal }: CutPlane) => dot(subtract(point, origin), normal) > 1e-6;

const FULL_TURN = Math.PI * 2;
const STEP = Math.PI / 24;

const isFullCircle = ({ length, radius, start, end }: EdgeInfo) =>
  radius === null || length / radius >= FULL_TURN - 1e-6 || Math.hypot(...subtract(start, end)) < 1e-6;

function curvePoints(edge: EdgeInfo): Vec3[] {
  const { curve, start, end, origin, direction, radius, length } = edge;
  if (curve === "line" || radius === null) return [start, end];
  const arm = subtract(start, origin);
  const side = cross(direction, arm);
  const at = (angle: number) => add(origin, add(scale(arm, Math.cos(angle)), scale(side, Math.sin(angle))));
  const turn = isFullCircle(edge) ? FULL_TURN : signedTurn(edge, arm, side, length / radius);
  const steps = Math.max(2, Math.ceil(Math.abs(turn) / STEP));
  return Array.from({ length: steps + 1 }, (_, index) => at((turn * index) / steps));
}

/** An arc may run either way around its axis. Its length tells which of the two it is. */
function signedTurn({ end, origin }: EdgeInfo, arm: Vec3, side: Vec3, turn: number): number {
  const toEnd = subtract(end, origin);
  const forward = (Math.atan2(dot(toEnd, side), dot(toEnd, arm)) + FULL_TURN) % FULL_TURN;
  const backward = FULL_TURN - forward;
  return Math.abs(forward - turn) <= Math.abs(backward - turn) ? forward : -backward;
}

function rotate({ rotation: [x, y, z, w] }: Transform, vector: Vec3): Vec3 {
  const axis: Vec3 = [x, y, z];
  const twice = scale(cross(axis, vector), 2);
  return add(add(vector, scale(twice, w)), cross(axis, twice));
}

const place = (transform: Transform, point: Vec3): Vec3 => add(rotate(transform, point), transform.translation);
