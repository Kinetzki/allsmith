import type { EdgeInfo, EntityId, FaceInfo, LeftOutEdge, Part, ShapeRef, SketchGeometry } from "../shared/contract";
import { frameOf } from "../shared/geometry/planes";
import { cross, dot, subtract, type Vec2, type Vec3 } from "../shared/geometry/vector";
import { newId } from "../shared/model/ids";
import { refusal } from "./refusal";
import { sketchPlane } from "./sketchPlane";
import { solidsOf } from "./solids";

/** In millimetres. What is no further apart lies at the same place. */
const SAME_PLACE = 1e-3;

const isAt = (a: Vec3, b: Vec3) => Math.hypot(...subtract(a, b)) < SAME_PLACE;

/** The faces of the stand-in are flat, or walls of holes. */
function liesOn({ start, origin, radius }: EdgeInfo, face: FaceInfo): boolean {
  const inPlane = (point: Vec3) => Math.abs(dot(subtract(point, face.origin), face.direction)) < SAME_PLACE;
  if (face.radius === null) return inPlane(start) && inPlane(origin);
  return radius === face.radius && Math.hypot(...cross(subtract(origin, face.origin), face.direction)) < SAME_PLACE;
}

/** Draws curves that follow edges of the body before the sketch, and tells which ones it cannot take. */
export function takeOver(part: Part, sketch: string, shapes: ShapeRef[], construction: boolean): LeftOutEdge[] {
  const at = part.features.findIndex(({ id }) => id === sketch);
  const kind = part.features[at]?.kind;
  if (kind?.type !== "sketch") throw refusal("INVALID_ARGS", "sketch: must name a sketch feature", { field: "sketch" });
  const { plane, entities } = kind.sketch;
  const bodies = solidsOf({ ...part, features: part.features.slice(0, at) }).map(({ topology }) => topology);
  const lying = sketchPlane(plane, { bodies });
  if (!lying) throw refusal("REF_LOST", "the face no longer exists");
  const { origin, x, y, normal } = frameOf(lying);
  const flat = (point: Vec3): Vec2 => [dot(subtract(point, origin), x), dot(subtract(point, origin), y)];
  const edges = bodies.flatMap((body) => body.edges);
  const edgeOf = (shape: ShapeRef | undefined) => edges.find(({ reference }) => reference.name === shape?.name);

  const wanted = shapes.flatMap((shape, index) => {
    if (part.features.slice(at).some(({ id }) => shape.name.startsWith(id))) {
      const field = `shapes[${index}]`;
      const reason = `the ${shape.kind} is made after the sketch, which can only follow what is there before it`;
      throw refusal("INVALID_ARGS", `${field}: ${reason}`, { field });
    }
    const face = bodies.flatMap(({ faces }) => faces).find(({ reference }) => reference.name === shape.name);
    const found = shape.kind === "face" ? edges.filter((edge) => face && liesOn(edge, face)) : [edgeOf(shape) ?? []].flat();
    if (found.length === 0) throw refusal("REF_LOST", `the ${shape.kind} no longer exists`, { reference: shape });
    return found;
  });

  const add = (geometry: SketchGeometry, follows?: ShapeRef): EntityId => {
    const id = newId();
    entities.push({ id, construction: follows !== undefined && construction, geometry, ...(follows && { follows }) });
    return id;
  };
  const corners = entities.flatMap(({ geometry, follows }) => {
    const edge = edgeOf(follows);
    if (!edge || geometry.type !== "line") return [];
    return [{ place: edge.start, point: geometry.start }, { place: edge.end, point: geometry.end }];
  });
  const corner = (place: Vec3): EntityId => {
    const known = corners.find((other) => isAt(other.place, place));
    const point = known?.point ?? add({ type: "point", at: flat(place) });
    if (!known) corners.push({ place, point });
    return point;
  };

  const outlineOf = ({ start, end, origin: middle }: EdgeInfo) =>
    [start, end, middle].map((point) => flat(point).map((value) => Math.round(value / SAME_PLACE)).join(" ")).sort().join();
  const followed = new Set(entities.flatMap(({ follows }) => (follows ? [follows.name] : [])));
  const outlines = new Set(edges.filter(({ reference }) => followed.has(reference.name)).map(outlineOf));
  const objection = (edge: EdgeInfo): string | undefined => {
    if (followed.has(edge.reference.name)) return "is followed already";
    if (edge.curve === "circle" && !isAt(cross(edge.direction, normal), [0, 0, 0])) return "is round and not parallel to the sketch";
    if (edge.curve === "line" && isAt(cross(edge.direction, normal), [0, 0, 0])) return "stands at a right angle to the sketch";
    return outlines.has(outlineOf(edge)) ? "would lie on another one" : undefined;
  };

  const leftOut: LeftOutEdge[] = [];
  for (const edge of wanted) {
    const reason = objection(edge);
    if (reason) {
      leftOut.push({ edge: edge.reference, reason });
      continue;
    }
    outlines.add(outlineOf(edge));
    if (edge.radius === null) add({ type: "line", start: corner(edge.start), end: corner(edge.end) }, edge.reference);
    else add({ type: "circle", center: add({ type: "point", at: flat(edge.origin) }), radius: edge.radius }, edge.reference);
  }
  if (leftOut.length === wanted.length) {
    const [first] = leftOut;
    const message = `the sketch cannot take the edge over: it ${first?.reason}`;
    throw refusal("INVALID_ARGS", message, { left_out: leftOut });
  }
  return leftOut;
}
