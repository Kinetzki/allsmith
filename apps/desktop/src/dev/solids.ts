import type { BodyTopology, EdgeInfo, FaceInfo, FeatureId, FeatureKind, Part, SketchEntity } from "../shared/contract";
import type { Vec2, Vec3 } from "../shared/geometry/vector";
import { switchedOff } from "./switchedOff";

/** Like a real mesh, `faces[i]` and `edges[i]` belong to the same places in the topology. */
export interface Solid {
  topology: BodyTopology;
  positions: number[];
  normals: number[];
  faces: { start: number; count: number }[];
  edgePoints: number[];
  edges: { start: number; count: number }[];
}

const STEPS = 48;

/** As the picture needs it: the light, and not what a screen is told. Nothing for the usual gray. */
export function paintOf({ color }: Part): { color?: [number, number, number, number] } {
  if (!color) return {};
  const light = (at: number) => {
    const part = Number.parseInt(color.slice(at, at + 2), 16) / 255;
    return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
  };
  return { color: [light(1), light(3), light(5), 1] };
}

/** Plates with through holes are all that the stand-in for the geometry kernel can build. */
export function solidsOf(part: Part): Solid[] {
  const off = switchedOff(part);
  const steps = part.features.filter(({ id }) => !off.has(id));
  const sketchOf = (feature: FeatureId) => {
    const kind = steps.find(({ id }) => id === feature)?.kind;
    return kind?.type === "sketch" ? kind.sketch.entities : [];
  };
  const holes = steps.flatMap(({ id, kind }) =>
    kind.type === "hole"
      ? pointsOf(sketchOf(kind.sketch)).map((at, index) => ({ feature: id, index, at, radius: kind.diameter / 2 }))
      : [],
  );
  const built: Solid[] = [];
  for (const { id, kind } of steps) {
    if (kind.type !== "extrude" || kind.operation.type !== "new_body") continue;
    const corners = pointsOf(sketchOf(kind.sketch));
    const height = heightOf(kind, built);
    if (corners.length >= 3 && height > 0) built.push(plate(id, corners, height, built.length === 0 ? holes : []));
  }
  return built;
}

/** Every plate stands on the XY plane, so one that ends at a face reaches up to that. */
function heightOf({ distance, until }: Extract<FeatureKind, { type: "extrude" }>, built: Solid[]): number {
  if (until?.type !== "face") return distance;
  const faces = built.flatMap(({ topology }) => topology.faces);
  const end = faces.find(({ reference }) => reference.name === until.face.name);
  return (end?.origin[2] ?? 0) + (until.offset ?? 0);
}

const pointsOf = (entities: SketchEntity[]): Vec2[] =>
  entities.flatMap(({ geometry }) => (geometry.type === "point" ? [geometry.at] : []));

export interface Hole {
  feature: FeatureId;
  index: number;
  at: Vec2;
  radius: number;
}

/** Where a plate lies in balance that has holes. */
function balanced([area, middle]: [number, Vec2], holes: Hole[], height: number): Vec3 {
  const pieces: [number, Vec2][] = [[area, middle], ...holes.map(({ radius, at }): [number, Vec2] => [-Math.PI * radius ** 2, at])];
  const whole = pieces.reduce((sum, [piece]) => sum + piece, 0);
  const along = (axis: 0 | 1) => pieces.reduce((sum, [piece, at]) => sum + piece * at[axis], 0) / whole;
  return [along(0), along(1), height / 2];
}

export function plate(feature: FeatureId, corners: Vec2[], height: number, holes: Hole[]): Solid {
  const [xs, ys] = [corners.map(([x]) => x), corners.map(([, y]) => y)];
  const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  const [width, depth] = [x1 - x0, y1 - y0];
  const holeArea = holes.reduce((sum, { radius }) => sum + Math.PI * radius ** 2, 0);
  const rims = holes.reduce((sum, { radius }) => sum + 2 * Math.PI * radius, 0);
  const solid: Solid = {
    topology: {
      body: { feature, index: 0 },
      volume: (width * depth - holeArea) * height,
      area: 2 * (width * depth - holeArea) + (2 * (width + depth) + rims) * height,
      center: balanced([width * depth, [(x0 + x1) / 2, (y0 + y1) / 2]], holes, height),
      bounds_min: [x0, y0, 0],
      bounds_max: [x1, y1, height],
      faces: [],
      edges: [],
    },
    positions: [],
    normals: [],
    faces: [],
    edgePoints: [],
    edges: [],
  };

  const addFace = (name: string, info: Omit<FaceInfo, "reference">, triangles: [Vec3, Vec3][]) => {
    solid.faces.push({ start: solid.positions.length / 3, count: triangles.length });
    for (const [point, normal] of triangles) {
      solid.positions.push(...point);
      solid.normals.push(...normal);
    }
    solid.topology.faces.push({ reference: { kind: "face", name, neighbors: [] }, ...info });
  };
  const addEdge = (name: string, info: Omit<EdgeInfo, "reference">, points: Vec3[]) => {
    solid.edges.push({ start: solid.edgePoints.length / 3, count: points.length });
    for (const point of points) solid.edgePoints.push(...point);
    solid.topology.edges.push({ reference: { kind: "edge", name, neighbors: [] }, ...info });
  };

  const outline: Vec2[] = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
  const cells = holes.length > 0 ? cellsAround([...holes].sort((a, b) => a.at[0] - b.at[0]), [x0, x1, y0, y1]) : [outline];
  const middle: Vec3 = [(x0 + x1) / 2, (y0 + y1) / 2, 0];
  for (const [side, z, up] of [["bottom", 0, -1], ["top", height, 1]] as const) {
    const normal: Vec3 = [0, 0, up];
    const flat = cells.flatMap((cell) => fan(cell, up < 0)).map(([x, y]): [Vec3, Vec3] => [[x, y, z], normal]);
    const area = width * depth - holeArea;
    addFace(`${feature}/${side}`, { surface: "plane", origin: [middle[0], middle[1], z], direction: normal, x_direction: [1, 0, 0], area, radius: null }, flat);
  }
  outline.forEach(([ax, ay], index) => {
    const [bx, by] = outline[(index + 1) % 4] as Vec2;
    const length = Math.hypot(bx - ax, by - ay);
    const along: Vec3 = [(bx - ax) / length, (by - ay) / length, 0];
    const normal: Vec3 = [along[1], -along[0], 0];
    const quad: Vec3[] = [[ax, ay, 0], [bx, by, 0], [bx, by, height], [ax, ay, 0], [bx, by, height], [ax, ay, height]];
    addFace(
      `${feature}/side/${index}`,
      { surface: "plane", origin: [(ax + bx) / 2, (ay + by) / 2, height / 2], direction: normal, x_direction: along, area: length * height, radius: null },
      quad.map((point) => [point, normal]),
    );
    const straight = (name: string, start: Vec3, end: Vec3, direction: Vec3) =>
      addEdge(
        `${feature}/${name}/${index}`,
        {
          curve: "line",
          start,
          end,
          origin: [(start[0] + end[0]) / 2, (start[1] + end[1]) / 2, (start[2] + end[2]) / 2],
          direction,
          x_direction: normal,
          length: Math.hypot(end[0] - start[0], end[1] - start[1], end[2] - start[2]),
          radius: null,
        },
        [start, end],
      );
    straight("bottom", [ax, ay, 0], [bx, by, 0], along);
    straight("top", [ax, ay, height], [bx, by, height], along);
    straight("upright", [ax, ay, 0], [ax, ay, height], [0, 0, 1]);
  });
  for (const { feature: owner, index, at, radius } of holes) {
    const ring = Array.from({ length: STEPS + 1 }, (_, step) => (2 * Math.PI * step) / STEPS);
    const on = (angle: number, z: number): Vec3 => [at[0] + radius * Math.cos(angle), at[1] + radius * Math.sin(angle), z];
    const inward = (angle: number): Vec3 => [-Math.cos(angle), -Math.sin(angle), 0];
    const wall = ring.slice(1).flatMap((to, step): [Vec3, Vec3][] => {
      const from = ring[step] ?? 0;
      return ([[from, 0], [from, height], [to, height], [from, 0], [to, height], [to, 0]] as const).map(([angle, z]) => [on(angle, z), inward(angle)]);
    });
    addFace(
      `${owner}/wall/${index}`,
      { surface: "cylinder", origin: [at[0], at[1], height / 2], direction: [0, 0, 1], x_direction: [1, 0, 0], area: 2 * Math.PI * radius * height, radius },
      wall,
    );
    for (const [end, z] of [["bottom", 0], ["top", height]] as const) {
      addEdge(
        `${owner}/${end}/${index}`,
        { curve: "circle", start: on(0, z), end: on(0, z), origin: [at[0], at[1], z], direction: [0, 0, 1], x_direction: [1, 0, 0], length: 2 * Math.PI * radius, radius },
        ring.map((angle) => on(angle, z)),
      );
    }
  }
  return solid;
}

/** Splits the plate into one ring-shaped cell per hole, each as a strip of quads. */
function cellsAround(holes: Hole[], [x0, x1, y0, y1]: [number, number, number, number]): Vec2[][] {
  return holes.flatMap(({ at: [cx, cy], radius }, index) => {
    const before = holes[index - 1];
    const after = holes[index + 1];
    const left = before ? (before.at[0] + cx) / 2 : x0;
    const right = after ? (after.at[0] + cx) / 2 : x1;
    const corners = [[right, y1], [left, y1], [left, y0], [right, y0]].map(([x = 0, y = 0]) => Math.atan2(y - cy, x - cx));
    const angles = [...Array.from({ length: STEPS }, (_, step) => (2 * Math.PI * step) / STEPS - Math.PI), ...corners].sort((a, b) => a - b);
    const outer = (angle: number): Vec2 => {
      const [dx, dy] = [Math.cos(angle), Math.sin(angle)];
      const reachX = dx > 0 ? (right - cx) / dx : dx < 0 ? (left - cx) / dx : Infinity;
      const reachY = dy > 0 ? (y1 - cy) / dy : dy < 0 ? (y0 - cy) / dy : Infinity;
      const reach = Math.min(reachX, reachY);
      return [cx + dx * reach, cy + dy * reach];
    };
    const inner = (angle: number): Vec2 => [cx + radius * Math.cos(angle), cy + radius * Math.sin(angle)];
    return angles.map((from, step) => {
      const to = angles[(step + 1) % angles.length] ?? from;
      return [inner(from), outer(from), outer(to), inner(to)];
    });
  });
}

function fan(cell: Vec2[], isTurned: boolean): Vec2[] {
  const [first, ...rest] = cell;
  if (!first) return [];
  return rest.slice(1).flatMap((point, index) => {
    const previous = rest[index] ?? point;
    return isTurned ? [first, point, previous] : [first, previous, point];
  });
}
