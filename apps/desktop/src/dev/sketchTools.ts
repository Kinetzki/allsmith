import type {
  ConstraintRule,
  EntityId,
  Project,
  Sketch,
  SketchGeometry,
  SketchPlace,
  SketchPreview,
  SketchTool,
} from "../shared/contract";
import { distance2, middle2, type Vec2 } from "../shared/geometry/vector";
import { newId } from "../shared/model/ids";
import { find } from "./lists";
import { refusal } from "./refusal";

export const TOOL_LABELS: Record<SketchTool["type"], string> = {
  slot: "Draw slot",
  polygon: "Draw polygon",
  round_corner: "Round corner",
  bevel_corner: "Bevel corner",
  trim: "Trim curve",
  offset: "Offset curves",
  mirror: "Mirror in sketch",
};

type Of<T extends SketchTool["type"]> = Extract<SketchTool, { type: T }>;

const refuse = (message: string, details: { field: string } | { at_most: number } | null = null) =>
  refusal("INVALID_ARGS", message, details);
const moved = ([x, y]: Vec2, [dx, dy]: Vec2, by: number): Vec2 => [x + dx * by, y + dy * by];
const towards = (degrees: number): Vec2 => [Math.cos((degrees * Math.PI) / 180), Math.sin((degrees * Math.PI) / 180)];
const leftOf = ([x, y]: Vec2): Vec2 => [-y, x];
const wayTo = (from: Vec2, to: Vec2): Vec2 => moved([0, 0], [to[0] - from[0], to[1] - from[1]], 1 / distance2(from, to));

export function sketchIn(project: Project, part: string, sketch: string): Sketch {
  const { kind } = find(find(project.parts, part).features, sketch);
  if (kind.type !== "sketch") throw refuse("sketch: must name a sketch feature", { field: "sketch" });
  return kind.sketch;
}

/** The sketch as it would be after the tool. Corners and chains only of lines, and a trimmed curve goes as a whole. */
export function drawnWith(before: Sketch, tool: SketchTool): Sketch {
  const draft = new Draft(structuredClone(before));
  if (tool.type === "slot") drawSlot(draft, tool);
  else if (tool.type === "polygon") drawPolygon(draft, tool);
  else if (tool.type === "round_corner" || tool.type === "bevel_corner") cutCorner(draft, tool);
  else if (tool.type === "trim") draft.remove(tool.curve);
  else if (tool.type === "offset") offsetLines(draft, tool);
  else mirrorAll(draft, tool);
  return draft.sketch;
}

export function previewOf(before: Sketch, after: Sketch): SketchPreview {
  const textOf = (sketch: Sketch) => new Map(sketch.entities.map(({ id, geometry }) => [id, JSON.stringify(geometry)]));
  const [old, now] = [textOf(before), textOf(after)];
  const made = after.entities.filter(({ id }) => old.get(id) !== now.get(id));
  const shown = new Set(made.flatMap(({ id, geometry }) => [id, ...Object.values(geometry).filter((value) => typeof value === "string")]));
  return {
    entities: after.entities.filter(({ id }) => shown.has(id)),
    replaced: before.entities.filter(({ id }) => old.get(id) !== now.get(id)).map(({ id }) => id),
    dropped: before.constraints.filter(({ id }) => !after.constraints.some((rule) => rule.id === id)).map(({ id }) => id),
  };
}

class Draft {
  constructor(readonly sketch: Sketch) {}

  add(geometry: SketchGeometry, construction = false): EntityId {
    const id = newId();
    this.sketch.entities.push({ id, construction, geometry });
    return id;
  }

  point = (at: Vec2) => this.add({ type: "point", at });
  line = (start: EntityId, end: EntityId, construction = false) => this.add({ type: "line", start, end }, construction);

  center = (place: SketchPlace): EntityId => (typeof place === "string" ? place : this.point(place));

  rule(rule: ConstraintRule): void {
    this.sketch.constraints.push({ id: newId(), rule });
  }

  at(id: EntityId): Vec2 {
    const { geometry } = find(this.sketch.entities, id);
    if (geometry.type !== "point") throw refuse("a point is needed here");
    return geometry.at;
  }

  endsOf(line: EntityId): { start: EntityId; end: EntityId } {
    const { geometry } = find(this.sketch.entities, line);
    if (geometry.type !== "line") throw refuse("choose one closed outline, or one open chain of lines");
    return geometry;
  }

  remove(id: EntityId): void {
    find(this.sketch.entities, id);
    this.sketch.entities = this.sketch.entities.filter((entity) => entity.id !== id);
    this.sketch.constraints = this.sketch.constraints.filter(({ rule }) => !Object.values(rule).includes(id));
  }
}

function drawSlot(draft: Draft, { from, to, width, construction }: Of<"slot">): void {
  const [first, last] = [draft.center(from), draft.center(to)];
  const [a, b] = [draft.at(first), draft.at(last)];
  const left = leftOf(wayTo(a, b));
  const beside = (center: Vec2, by: number) => draft.point(moved(center, left, by));
  const [half, other] = [width / 2, -width / 2];
  const [a1, b1, b2, a2] = [beside(a, other), beside(b, other), beside(b, half), beside(a, half)];
  const side = draft.line(a1, b1, construction);
  draft.add({ type: "arc", center: last, start: b1, end: b2 }, construction);
  draft.line(b2, a2, construction);
  draft.add({ type: "arc", center: first, start: a2, end: a1 }, construction);
  draft.rule({ type: "distance", a: first, b: last, value: distance2(a, b) });
  draft.rule({ type: "distance", a: b2, b: side, value: width });
}

function drawPolygon(draft: Draft, { center, sides, across, angle, construction }: Of<"polygon">): void {
  if (sides < 3 || sides > 50) throw refuse("sides has to be from 3 to 50", { field: "sides" });
  const middle = draft.center(center);
  const [at, radius] = [draft.at(middle), across / 2 / Math.cos(Math.PI / sides)];
  draft.add({ type: "circle", center: middle, radius }, true);
  const corners = Array.from({ length: sides }, (_, index) =>
    draft.point(moved(at, towards(angle + (360 / sides) * (index - 0.5)), radius)),
  );
  const lines = corners.map((corner, index) => draft.line(corner, corners[(index + 1) % sides]!, construction));
  draft.rule({ type: "distance", a: middle, b: lines[0]!, value: across / 2 });
}

/** Makes both lines of the corner shorter and joins them with an arc or a line. */
function cutCorner(draft: Draft, tool: Of<"round_corner"> | Of<"bevel_corner">): void {
  const { point } = tool;
  const corner = draft.at(point);
  const sides = draft.sketch.entities.flatMap(({ id, geometry }) =>
    geometry.type === "line" && [geometry.start, geometry.end].includes(point) ? [draft.endsOf(id)] : [],
  );
  if (sides.length !== 2) throw refuse("two curves have to end in this point, and at an angle");
  const far = sides.map(({ start, end }) => draft.at(start === point ? end : start));
  const ways = far.map((end) => wayTo(corner, end));
  const half = Math.acos(ways[0]![0] * ways[1]![0] + ways[0]![1] * ways[1]![1]) / 2;
  const shorter = tool.type === "round_corner" ? 1 / Math.tan(half) : 1;
  const size = tool.type === "round_corner" ? tool.radius : tool.size;
  const most = Math.min(...far.map((end) => distance2(corner, end))) / shorter;
  // Just below the largest one, as the app finds it.
  const fits = (Math.round(most * 1e3) - 1) / 1e3;
  if (size >= most) throw refuse(`this does not fit, at most ${fits} mm do`, { at_most: most });

  const [first, last] = ways.map((way) => draft.point(moved(corner, way, size * shorter))) as [EntityId, EntityId];
  sides.forEach((side, index) => {
    const end = index === 0 ? first : last;
    if (side.start === point) side.start = end;
    else side.end = end;
  });
  find(draft.sketch.entities, point).construction = true;
  if (tool.type === "bevel_corner") {
    draft.line(first, last);
    draft.rule({ type: "distance", a: point, b: first, value: size });
    return;
  }
  const inward = wayTo(corner, middle2(draft.at(first), draft.at(last)));
  const center = draft.point(moved(corner, inward, size / Math.sin(half)));
  const isLeftTurn = leftOf(ways[0]!)[0] * ways[1]![0] + leftOf(ways[0]!)[1] * ways[1]![1] > 0;
  const [start, end] = isLeftTurn ? [last, first] : [first, last];
  draft.rule({ type: "radius", curve: draft.add({ type: "arc", center, start, end }), value: size });
}

/** Lines beside those of a chain, which has to be named in its order. */
function offsetLines(draft: Draft, { curves, distance, closed }: Of<"offset">): void {
  const lines = curves.map((curve) => draft.endsOf(curve));
  const isShared = (id: EntityId, other: { start: EntityId; end: EntityId }) => id === other.start || id === other.end;
  const corners = lines.map(({ start, end }, index) => {
    const next = lines[index + 1];
    const before = lines[index - 1];
    return (next ? isShared(end, next) : before && isShared(start, before)) ? start : end;
  });
  const [first, last] = [lines[0]!, lines.at(-1)!];
  const isRing = lines.length > 2 && isShared(corners[0]!, last);
  if (!isRing) corners.push(corners.at(-1) === last.start ? last.end : last.start);
  if (closed && isRing) throw refuse("closed is only for an open chain, this one is closed already", { field: "closed" });

  const places = corners.map((corner) => draft.at(corner));
  const count = places.length;
  const twiceTheArea = places.reduce((sum, [x, y], index) => {
    const [nextX, nextY] = places[(index + 1) % count]!;
    return sum + x * nextY - nextX * y;
  }, 0);
  const toLeft = isRing ? -Math.sign(twiceTheArea) * distance : distance;
  const wayAt = (index: number) => leftOf(wayTo(places[index]!, places[(index + 1) % count]!));
  const copies = places.map((place, index) => {
    const before = isRing || index > 0 ? wayAt((index + count - 1) % count) : undefined;
    const after = isRing || index < count - 1 ? wayAt(index) : undefined;
    const [a, b] = [before ?? after!, after ?? before!];
    const share = toLeft / (1 + a[0] * b[0] + a[1] * b[1]);
    return draft.point([place[0] + (a[0] + b[0]) * share, place[1] + (a[1] + b[1]) * share]);
  });
  copies.slice(1).forEach((copy, index) => draft.line(copies[index]!, copy));
  if (isRing) draft.line(copies.at(-1)!, copies[0]!);
  if (closed) for (const end of [0, count - 1]) draft.line(corners[end]!, copies[end]!);
  draft.rule({ type: "distance", a: copies[0]!, b: curves[lines.indexOf(first)]!, value: Math.abs(distance) });
}

function mirrorAll(draft: Draft, { entities, line }: Of<"mirror">): void {
  const { start, end } = draft.endsOf(line);
  const [from, way] = [draft.at(start), wayTo(draft.at(start), draft.at(end))];
  const copies = new Map<EntityId, EntityId>();
  const pointBehind = (point: EntityId): EntityId => {
    const known = copies.get(point);
    if (known) return known;
    const [x, y] = draft.at(point);
    const aside = (x - from[0]) * -way[1] + (y - from[1]) * way[0];
    const copy = Math.abs(aside) < 1e-6 ? point : draft.point(moved([x, y], leftOf(way), -2 * aside));
    copies.set(point, copy);
    if (copy !== point) draft.rule({ type: "symmetric", a: point, b: copy, line });
    return copy;
  };
  for (const { id, geometry, construction } of [...draft.sketch.entities].filter(({ id }) => entities.includes(id))) {
    if (geometry.type === "point") pointBehind(id);
    else if (geometry.type === "line") draft.line(pointBehind(geometry.start), pointBehind(geometry.end), construction);
    else if (geometry.type === "circle") draft.add({ ...geometry, center: pointBehind(geometry.center) }, construction);
    else {
      const [center, start, end] = [geometry.center, geometry.end, geometry.start].map(pointBehind) as [EntityId, EntityId, EntityId];
      draft.add({ type: "arc", center, start, end }, construction);
    }
  }
}
