import type { Shape } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";

/** In millimetres. Ends that are this near belong together (A177). */
const GAP = 0.01;

/** What belongs together end to end, such as the four sides of an edge. A closed shape stands for itself. */
export function loopsIn(shapes: Shape[]): Shape[][] {
  const parents = shapes.map((_, index) => index);
  const rootOf = (index: number): number => {
    let root = index;
    for (let parent = parents[root]; parent !== undefined && parent !== root; parent = parents[root]) root = parent;
    return root;
  };
  const byCell = new Map<string, number>();
  shapes.forEach((shape, index) => {
    for (const [x, y] of endsOf(shape)) {
      const [column, row] = [Math.round(x / GAP), Math.round(y / GAP)];
      for (const near of NEIGHBOURS) {
        const other = byCell.get(`${column + near[0]} ${row + near[1]}`);
        if (other !== undefined) parents[rootOf(other)] = rootOf(index);
      }
      byCell.set(`${column} ${row}`, index);
    }
  });
  const loops = new Map<number, Shape[]>();
  shapes.forEach((shape, index) => {
    const root = rootOf(index);
    const loop = loops.get(root);
    if (loop) loop.push(shape);
    else loops.set(root, [shape]);
  });
  return [...loops.values()];
}

const STEPS = [-1, 0, 1];
const NEIGHBOURS = STEPS.flatMap((x) => STEPS.map((y): Vec2 => [x, y]));

function endsOf(shape: Shape): Vec2[] {
  switch (shape.type) {
    case "lines":
    case "curve":
      return [shape.points[0], shape.points.at(-1)].filter((point) => point !== undefined);
    case "arc":
      return [shape.start, shape.end];
    case "polygon":
    case "rectangle":
    case "circle":
      return [];
  }
}
