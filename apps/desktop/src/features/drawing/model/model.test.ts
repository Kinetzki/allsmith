import { describe, expect, it } from "vitest";

import { renderSheet } from "../../../dev/renderSheet";
import { id, IDS, sampleProject } from "../../../dev/sample";
import type { Drawing, EdgeInfo, Topology, Transform, ViewAxes, ViewKind, ViewSide } from "../../../shared/contract";
import type { Vec2, Vec3 } from "../../../shared/geometry/vector";
import { type ViewEdge, viewEdges } from "./edges";
import { keepInLine, movedTo, sectionName, sideOf } from "./placing";
import { cutOf, sectionKind } from "./sections";
import { formatScale, paperOf, parseScale, sheetFrame } from "./sheets";
import { subjectOf } from "./subjects";

const PARENT = id(41);
const CHILD = id(42);

function drawing(...kinds: ViewKind[]): Drawing {
  const [sample] = sampleProject().drawings;
  const views = kinds.map((kind, index) => ({ id: id(41 + index), name: `View ${index + 1}`, position: [100, 100] as Vec2, kind }));
  return { ...sample!, sheet: { width: 420, height: 297, scale: 1, projection: "third" }, views, dimensions: [] };
}

const model = { type: "part", id: IDS.bracket } as const;
const FRONT_VIEW: ViewKind = { type: "base", model, direction: "front" };
const expectPoint = (actual: Vec2, expected: Vec2) => expected.forEach((value, axis) => expect(actual[axis]).toBeCloseTo(value, 9));

const FRONT: ViewAxes = { right: [1, 0, 0], up: [0, 0, 1] };
const TOP: ViewAxes = { right: [1, 0, 0], up: [0, 1, 0] };
const RIGHT: ViewAxes = { right: [0, 1, 0], up: [0, 0, 1] };

describe("what a view shows", () => {
  it("shows its base view's model, and only a section is cut", () => {
    const cut = { origin: [0, 5, 0], normal: [0, 1, 0] } satisfies { origin: Vec3; normal: Vec3 };
    const sheet = drawing(
      FRONT_VIEW,
      { type: "section", parent: PARENT, ...cut },
      { type: "projected", parent: CHILD, side: "right" },
    );
    expect(subjectOf(sheet, PARENT)).toEqual({ model, section: undefined });
    expect(subjectOf(sheet, CHILD)).toEqual({ model, section: cut });
    expect(subjectOf(sheet, id(43))).toEqual({ model, section: undefined });
  });

  it("does not follow views in circles", () => {
    expect(subjectOf(drawing({ type: "projected", parent: PARENT, side: "left" }), PARENT)).toBeUndefined();
    expect(subjectOf(drawing({ type: "projected", parent: id(99), side: "left" }), PARENT)).toBeUndefined();
  });
});

describe("sections", () => {
  it.each([
    ["front", FRONT, { line: "vertical", at: 15, isFlipped: false }, [15, 0, 0], [-1, 0, 0]],
    ["front", FRONT, { line: "horizontal", at: 6, isFlipped: true }, [0, 0, 6], [0, 0, 1]],
    ["top", TOP, { line: "horizontal", at: 25, isFlipped: false }, [0, 25, 0], [0, -1, 0]],
    ["right", RIGHT, { line: "vertical", at: -8, isFlipped: true }, [0, -8, 0], [0, 1, 0]],
  ] as const)("cuts the %s view %j with %j", (_, axes, cut, origin, normal) => {
    const kind = sectionKind(PARENT, structuredClone(axes) as ViewAxes, cut);
    expect(kind).toEqual({ type: "section", parent: PARENT, origin, normal });
    expect(kind.type === "section" && cutOf(kind, structuredClone(axes) as ViewAxes)).toEqual(cut);
  });

  it("does not guess at a cut that is not square to its parent", () => {
    expect(cutOf({ type: "section", parent: PARENT, origin: [0, 0, 0], normal: [1, 0, 1] }, FRONT)).toBeUndefined();
  });
});

describe("edges in views", () => {
  const edge = (part: Partial<EdgeInfo>): EdgeInfo => ({
    reference: { kind: "edge", name: "e", neighbors: [] },
    curve: "line",
    start: [0, 0, 0],
    end: [10, 0, 0],
    origin: [5, 0, 0],
    direction: [1, 0, 0],
    x_direction: [0, 1, 0],
    length: 10,
    radius: null,
    ...part,
  });
  const show = (info: EdgeInfo, placement?: Transform, axes = TOP): ViewEdge[] => {
    const topology: Topology = {
      bodies: [{ body: { feature: "f", index: 0 }, volume: 0, area: 0, center: [0, 0, 0], bounds_min: [0, 0, 0], bounds_max: [0, 0, 0], faces: [], edges: [info] }],
    };
    return viewEdges({ axes, section: undefined, members: [{ instance: null, member: { part: "p" }, placement }], topologies: { p: topology } });
  };

  it("places an edge like the assembly places its part", () => {
    // A quarter turn about Z, then 100 to the right.
    const [shown] = show(edge({}), { translation: [100, 0, 0], rotation: [0, 0, Math.SQRT1_2, Math.SQRT1_2] });
    expectPoint(shown!.points[0]!, [100, 0]);
    expectPoint(shown!.points[1]!, [100, 10]);
  });

  it.each([
    ["a quarter", 5 * (Math.PI / 2), [0, 5, 0], [Math.SQRT1_2 * 5, Math.SQRT1_2 * 5]],
    ["a quarter backwards", 5 * (Math.PI / 2), [0, -5, 0], [Math.SQRT1_2 * 5, -Math.SQRT1_2 * 5]],
    ["three quarters", 5 * (3 * Math.PI) / 2, [0, -5, 0], [-Math.SQRT1_2 * 5, Math.SQRT1_2 * 5]],
  ] as [string, number, Vec3, Vec2][])("follows %s of a circle the right way around", (_, length, end, middle) => {
    const arc = edge({ curve: "circle", start: [5, 0, 0], end, origin: [0, 0, 0], direction: [0, 0, 1], radius: 5, length });
    const [shown] = show(arc);
    expect(shown?.isClosed).toBe(false);
    expectPoint(shown!.points[(shown!.points.length - 1) / 2]!, middle);
    expectPoint(shown!.points.at(-1)!, [end[0], end[1]]);
  });

  it("turns the model as the view reports, and knows what lies nearer to the reader", () => {
    const upright = edge({ start: [10, -5, 0], end: [10, -5, 5] });
    const [front] = show(upright, undefined, FRONT);
    expect(front).toMatchObject({ points: [[10, 0], [10, 5]], depth: 5 });
    const [right] = show(upright, undefined, RIGHT);
    expect(right).toMatchObject({ points: [[-5, 0], [-5, 5]], depth: 10 });
  });

  it("leaves out freeform curves, which carry no dimension", () => {
    expect(show(edge({ curve: "other" }))).toEqual([]);
  });
});

describe("placing views", () => {
  it.each([
    [[50, 5], "right"],
    [[-50, 5], "left"],
    [[5, 50], "above"],
    [[5, -50], "below"],
  ] as [Vec2, ViewSide][])("finds the side for %j", (by, side) => {
    expect(sideOf([100, 100], [100 + by[0], 100 + by[1]])).toBe(side);
  });

  it.each([
    ["left", [20, 104], [20, 100]],
    ["right", [180, 104], [180, 100]],
    ["above", [96, 180], [100, 180]],
    ["below", [96, 20], [100, 20]],
  ] as [ViewSide, Vec2, Vec2][])("keeps a view to the %s in line with its parent and stops it there", (side, to, kept) => {
    const parent: Vec2 = [100, 100];
    expect(keepInLine(side, parent, to)).toEqual(kept);
    expect(keepInLine(side, parent, [200 - to[0], 200 - to[1]])).toEqual(parent);
  });

  it("moves base views freely and projected ones only along their line", () => {
    const stored = drawing(FRONT_VIEW, { type: "projected", parent: PARENT, side: "right" });
    const [base, projected] = stored.views;
    const sheet = renderSheet(stored, { ...sampleProject(), parts: [] }, new Set());
    expect(movedTo(sheet, base!, [250, 130])).toEqual([250, 130]);
    expect(movedTo(sheet, projected!, [250, 130])).toEqual([250, 100]);
  });

  it("letters sections in order", () => {
    const sheet = drawing(FRONT_VIEW);
    expect(sectionName(sheet)).toBe("Section A-A");
    sheet.views[0]!.name = "Section A-A";
    expect(sectionName(sheet)).toBe("Section B-B");
  });
});

describe("sheets", () => {
  it.each([
    ["1:2", 0.5],
    ["2 : 1", 2],
    ["0.25", 0.25],
    ["1:3", 1 / 3],
    ["0:1", undefined],
    ["1:0", undefined],
    ["-1:2", undefined],
    ["half", undefined],
  ])("reads the scale %s", (text, scale) => expect(parseScale(text)).toBe(scale));

  it("shows scales as ratios", () => {
    expect([1, 0.5, 5, 1 / 3].map(formatScale)).toEqual(["1:1", "1:2", "5:1", "1:3"]);
  });

  it("puts the title block where the exports put it, shrunk on small sheets", () => {
    const [sample] = sampleProject().drawings;
    const frame = (width: number, height: number) =>
      sheetFrame({ sheet: { width, height, scale: 0.5, projection: "first" }, title_block: sample!.title_block, units: "inches" });
    const { block, border, cells } = frame(420, 297);
    expect(block).toEqual({ x: 230, y: 10, width: 180, height: 36 });
    expect(border).toEqual({ x: 20, y: 10, width: 390, height: 277 });
    expect(cells.find(({ label }) => label === "Units")).toMatchObject({ x: 390, y: 10, width: 20, value: { text: "in" } });
    expect(cells.find(({ label }) => label === "Scale")).toMatchObject({ x: 360, y: 10, width: 30, value: { text: "1:2" } });
    expect(frame(210, 105).block).toEqual({ x: 115, y: 5, width: 90, height: 18 });
    expect(paperOf({ width: 297, height: 210, scale: 1, projection: "first" })?.name).toBe("A4 landscape");
  });

  it.each([
    [undefined, [80], []],
    [" \n", [80], []],
    ["ISO 2768-m", [45], [{ x: 375, y: 36, width: 35, height: 10, value: { text: "ISO 2768-m" } }]],
  ])("T-DRAWUI-11 gives the general tolerance %j a cell beside the material", (tolerances, widths, cells) => {
    const [sample] = sampleProject().drawings;
    const sheet = { width: 420, height: 297, scale: 1, projection: "first" } as const;
    const shown = sheetFrame({ sheet, title_block: { ...sample!.title_block, tolerances }, units: "millimeters" }).cells;
    const named = (name: string) => shown.filter(({ label }) => label === name);
    expect(named("Material").map(({ width }) => width)).toEqual(widths);
    expect(named("General tolerance")).toMatchObject(cells);
  });
});
