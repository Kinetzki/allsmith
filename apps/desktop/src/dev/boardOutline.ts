import type { BoardOutline, Point, Project, Shape, SketchGeometry } from "../shared/contract";
import { areaOf, type Box, boxAround } from "../shared/flat/box";
import { pointsOf } from "../shared/flat/shapes";

/** In millimetres. Ends that are this near belong together (A177). */
const GAP = 0.01;

interface Figure {
  shapes: Shape[];
  extent: Box;
}

/** What is drawn as the edge of a board: the largest figure first, then those that are cut out of it. */
export function figuresOf(outline: BoardOutline, project: Project): Figure[] {
  const figures: Shape[][] = [];
  for (const shape of shapesOf(outline, project)) {
    const joined = figures.filter((figure) => figure.some((other) => isJoined(shape, other)));
    for (const figure of joined) figures.splice(figures.indexOf(figure), 1);
    figures.push([...joined.flat(), shape]);
  }
  return figures
    .flatMap((shapes): Figure[] => {
      const extent = boxAround(shapes.flatMap(pointsOf));
      return extent ? [{ shapes, extent }] : [];
    })
    .toSorted((a, b) => areaOf(b.extent) - areaOf(a.extent));
}

const isJoined = (a: Shape, b: Shape): boolean =>
  endsOf(a).some((end) => endsOf(b).some((other) => Math.hypot(end[0] - other[0], end[1] - other[1]) <= GAP));

/** Nothing for a shape that is closed by itself. */
function endsOf(shape: Shape): Point[] {
  if (shape.type === "arc") return [shape.start, shape.end];
  if (shape.type !== "lines" && shape.type !== "curve") return [];
  return [shape.points[0], shape.points.at(-1)].filter((point) => point !== undefined);
}

function shapesOf(outline: BoardOutline, { parts }: Project): Shape[] {
  if (outline.type === "own") return outline.shapes;
  if (outline.type === "none") return [];
  const step = parts.find(({ id }) => id === outline.part)?.features.find(({ id }) => id === outline.sketch);
  if (step?.kind.type !== "sketch") return [];
  const { entities } = step.kind.sketch;
  const drawn = entities.filter(({ construction }) => !construction).map(({ geometry }) => geometry);
  const points = new Map(entities.flatMap(({ id, geometry }) => (geometry.type === "point" ? [[id, geometry.at] as const] : [])));
  return drawn.flatMap((geometry) => drawnAs(geometry, (id) => points.get(id) ?? [0, 0]));
}

/** Points stay where they were drawn, because the stand-in does not solve constraints. */
function drawnAs(geometry: SketchGeometry, at: (id: string) => Point): Shape[] {
  switch (geometry.type) {
    case "point":
      return [];
    case "line":
      return [{ type: "lines", points: [at(geometry.start), at(geometry.end)] }];
    case "circle":
      return [{ type: "circle", center: at(geometry.center), radius: geometry.radius }];
    case "arc":
      return [arc(at(geometry.center), at(geometry.start), at(geometry.end))];
  }
}

/** Counterclockwise from its start to its end. */
function arc([x, y]: Point, start: Point, end: Point): Shape {
  const [from, to] = [start, end].map((point) => Math.atan2(point[1] - y, point[0] - x)) as [number, number];
  const turn = (to - from + 2 * Math.PI) % (2 * Math.PI) || 2 * Math.PI;
  const radius = Math.hypot(start[0] - x, start[1] - y);
  const middle: Point = [x + radius * Math.cos(from + turn / 2), y + radius * Math.sin(from + turn / 2)];
  return { type: "arc", start, middle, end };
}
