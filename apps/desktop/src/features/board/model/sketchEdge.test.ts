import { describe, expect, it } from "vitest";

import { partStateOf } from "../../../dev/partState";
import { id, IDS, rectangle, sampleProject } from "../../../dev/sample";
import type { BoardOutline, Point, Shape, SketchEntity } from "../../../shared/contract";
import { edgeOf } from "./edge";
import { inOwnShapes } from "./sketchEdge";

const FOLLOWED: BoardOutline = { type: "sketch", part: IDS.bracket, sketch: IDS.outline };
const [CENTER, START, END, CURVE] = [id(700), id(701), id(702), id(703)];

const entity = (name: string, geometry: SketchEntity["geometry"], construction = false): SketchEntity => ({
  id: name,
  construction,
  geometry,
});
const point = (name: string, at: Point) => entity(name, { type: "point", at });

/** A project whose first sketch has these entities, and what the app has built from it. */
function drawn(entities: SketchEntity[]) {
  const project = sampleProject();
  const [part] = project.parts;
  const [step] = part?.features ?? [];
  if (!part || step?.kind.type !== "sketch") throw new Error("The sample does not begin with a sketch.");
  step.kind.sketch.entities = entities;
  return { project, parts: { [part.id]: partStateOf(part, new Map()) } };
}

const arc = (start: Point, end: Point) =>
  drawn([point(CENTER, [0, 0]), point(START, start), point(END, end), entity(CURVE, { type: "arc", center: CENTER, start: START, end: END })]);

function middleOf(outline: BoardOutline): Point {
  const [shape] = outline.type === "own" ? outline.shapes : [];
  if (shape?.type !== "arc") throw new Error("There is no arc.");
  return shape.middle.map((value) => Number(value.toFixed(6)) + 0) as Point;
}

describe("T-BOARDUI-04 the edge that a sketch gives a board", () => {
  it("T-BOARDUI-04 is that of the board itself when it follows no sketch", () => {
    const own: BoardOutline = { type: "own", shapes: [{ type: "circle", center: [0, 0], radius: 5 }] };
    expect(inOwnShapes(own, drawn([]))).toBe(own);
    expect(inOwnShapes({ type: "none" }, drawn([]))).toEqual({ type: "none" });
  });

  it("T-BOARDUI-04 lies where the sketch does, without its lines for construction", () => {
    const diagonal = entity(id(710), { type: "line", start: id(700), end: id(702) }, true);
    const outline = inOwnShapes(FOLLOWED, drawn([...rectangle(700, 40, 30), diagonal]));
    const sides: Shape[] = [
      { type: "lines", points: [[0, 0], [40, 0]] },
      { type: "lines", points: [[40, 0], [40, 30]] },
      { type: "lines", points: [[40, 30], [0, 30]] },
      { type: "lines", points: [[0, 30], [0, 0]] },
    ];
    expect(outline).toEqual({ type: "own", shapes: sides });
    expect(edgeOf(outline)?.extent).toEqual({ min: [0, 0], max: [40, 30] });
  });

  it("T-BOARDUI-04 goes by the places and radii that the constraints give", () => {
    const state = drawn([point(CENTER, [0, 0]), entity(CURVE, { type: "circle", center: CENTER, radius: 1 })]);
    const built = state.parts[IDS.bracket];
    Object.assign(built?.sketch_points[IDS.outline] ?? {}, { [CENTER]: [5, 6] });
    Object.assign(built?.sketch_radii[IDS.outline] ?? {}, { [CURVE]: 2.5 });
    expect(inOwnShapes(FOLLOWED, state)).toEqual({ type: "own", shapes: [{ type: "circle", center: [5, 6], radius: 2.5 }] });
  });

  it.each<[string, Point, Point, Point]>([
    ["a quarter", [10, 0], [0, 10], [7.071068, 7.071068]],
    ["three quarters", [0, 10], [10, 0], [-7.071068, -7.071068]],
    ["one across the angle where counting begins again", [0, -10], [0, 10], [10, 0]],
    ["a half below", [-10, 0], [10, 0], [0, -10]],
  ])("T-BOARDUI-04 runs counterclockwise along arcs: %s", (_, start, end, middle) => {
    expect(middleOf(inOwnShapes(FOLLOWED, arc(start, end)))).toEqual(middle);
  });

  it.each<[string, (state: ReturnType<typeof drawn>) => void]>([
    ["the part is gone", ({ project }) => void project.parts.shift()],
    ["the sketch is gone", ({ project }) => void project.parts[0]?.features.shift()],
    ["the sketch could not be built", ({ parts }) => {
      Object.assign(parts[IDS.bracket]?.features ?? {}, { [IDS.outline]: { type: "failed", error: "contradicts itself" } });
    }],
  ])("T-BOARDUI-04 is none when %s", (_, spoil) => {
    const state = drawn(rectangle(700, 40, 30));
    spoil(state);
    expect(inOwnShapes(FOLLOWED, state)).toEqual({ type: "none" });
  });
});
