import type {
  Dimension,
  DimensionTarget,
  DimensionTolerance,
  DisplayUnits,
  Drawing,
  DrawingView,
  EdgeInfo,
  Feature,
  InstanceId,
  Project,
  RenderedDimension,
  RenderedSheet,
  RenderedView,
  TextPiece,
  Transform,
  ViewAxes,
  ViewKind,
} from "../shared/contract";
import { add, dot, scale, type Vec2, type Vec3 } from "../shared/geometry/vector";
import { formatLength } from "../shared/units/length";
import { bodiesIn, wayOf } from "./assemblyBodies";
import { partNumbersOf, partsListOf, renderNote } from "./sheetNotes";
import { type Solid, solidsOf } from "./solids";

const FROM_TOP: ViewAxes = { right: [1, 0, 0], up: [0, 1, 0] };
/** What first angle puts to the right of a top view: the model seen from its left. */
const FROM_LEFT: ViewAxes = { right: [0, 0, 1], up: [0, 1, 0] };

type Loading = ReadonlySet<string>;

/** Draws models as wireframes from above or from the left, which is all the demo needs. */
export function renderSheet(drawing: Drawing, project: Project, loading: Loading): RenderedSheet {
  return {
    sheet: drawing.sheet,
    units: project.units,
    title_block: drawing.title_block,
    views: drawing.views.map((view) => renderView(drawing, view, project, loading)),
    notes: notesOf(drawing, undefined).map((note) => renderNote(note, [0, 0], () => undefined)),
    parts_list: partsListOf(drawing, project),
  };
}

const notesOf = ({ notes = [] }: Drawing, view: string | undefined) => notes.filter((note) => note.view === view);

function renderView(drawing: Drawing, view: DrawingView, project: Project, loading: Loading): RenderedView {
  const { id, name, kind } = view;
  const { hidden } = view.lines ?? { hidden: true };
  const position = drawnAt(drawing, view);
  const base = baseOf(drawing, view);
  if (base?.kind.type !== "base") {
    return { id, name, position, axes: null, outcome: { type: "failed", reason: "its parent view does not exist" } };
  }
  const axes = kind.type === "base" ? FROM_TOP : FROM_LEFT;
  const failed = (reason: string): RenderedView => ({ id, name, position, axes, outcome: { type: "failed", reason } });
  const { model, exploded = 0 } = base.kind;
  const shown = shownBy(base.kind, project, loading);
  if (!shown) return failed(`the ${model.type} it shows was deleted`);
  const { lines, placements } = shown;
  if (lines.length === 0) return failed(`the ${model.type} has no solid yet`);

  const flat = (point: Vec3): Vec2 => [dot(point, axes.right), dot(point, axes.up)];
  const { scale: paperScale } = drawing.sheet;
  const middle = (axis: 0 | 1) => {
    const values = lines.flatMap(({ points }) => points.map((point) => flat(point)[axis]));
    return (Math.min(...values) + Math.max(...values)) / 2;
  };
  const origin: Vec2 = [position[0] - middle(0) * paperScale, position[1] - middle(1) * paperScale];
  const toPaper = (point: Vec3): Vec2 => {
    const [x, y] = flat(point);
    return [origin[0] + x * paperScale, origin[1] + y * paperScale];
  };
  const middleOf = (which: Line[]): Vec2 => {
    const points = which.flatMap((line) => line.points.map(toPaper));
    const mean = (axis: 0 | 1) => points.reduce((sum, point) => sum + point[axis], 0) / points.length;
    return [mean(0), mean(1)];
  };
  const spotOf = ({ instance, shape }: DimensionTarget) => {
    const line = lines.find((line) => line.instance === instance && line.edge.reference.name === shape.name);
    return line && middleOf([line]);
  };
  const onPaper = {
    assembly: model.type === "assembly" ? project.assemblies.find(({ id }) => id === model.id) : undefined,
    centre: position,
    top: Math.max(...lines.flatMap(({ points }) => points.map((point) => toPaper(point)[1]))),
    middles: Object.fromEntries(
      Object.keys(placements).map((instance) => [instance, middleOf(lines.filter((line) => line.instance === instance))]),
    ),
  };
  const isRound = ({ edge }: Line) => edge.curve === "circle";
  const drawn = (which: Line[]) => which.map(({ points }) => points.map(toPaper));
  return {
    id,
    name,
    position,
    axes,
    outcome: {
      type: "drawn",
      model_origin: origin,
      placements,
      visible: drawn(kind.type === "base" ? lines : lines.filter((line) => !isRound(line))),
      hidden: drawn(kind.type === "base" || !hidden ? [] : lines.filter(isRound)),
      smooth: [],
      cut_faces: [],
      hatch: [],
      dimensions: drawing.dimensions
        .filter((dimension) => dimension.view === id)
        .map((dimension) =>
          renderDimension(dimension, {
            centre: position,
            lines,
            steps: project.parts.flatMap(({ features }) => features),
            isExploded: exploded > 0,
            toPaper,
            scale: paperScale,
            units: project.units,
          }),
        ),
      cutting_lines: [],
      notes: notesOf(drawing, id).map((note) => renderNote(note, position, spotOf)),
      part_numbers: partNumbersOf(view, project, onPaper),
    },
  };
}

interface Line {
  instance: InstanceId | null;
  /** Where the view shows it. */
  edge: EdgeInfo;
  points: Vec3[];
}

interface Shown {
  lines: Line[];
  placements: Record<InstanceId, Transform>;
}

/** What a base view shows, where it shows it. Undefined when the model is gone. */
function shownBy(
  { model, exploded = 0 }: Extract<ViewKind, { type: "base" }>,
  project: Project,
  loading: Loading,
): Shown | undefined {
  if (model.type === "part") {
    const part = project.parts.find(({ id }) => id === model.id);
    return part && { lines: solidsOf(part).flatMap((solid) => linesOf(solid, null, [0, 0, 0])), placements: {} };
  }
  const assembly = project.assemblies.find(({ id }) => id === model.id);
  if (!assembly) return undefined;
  const bodies = bodiesIn(project, assembly, loading).map(({ instance, solid, placement }) => {
    const translation = add(placement.translation, scale(wayOf(assembly, instance), exploded));
    return { instance, solid, placement: { ...placement, translation } };
  });
  return {
    lines: bodies.flatMap(({ solid, instance, placement }) => linesOf(solid, instance, placement.translation)),
    placements: Object.fromEntries(bodies.map(({ instance, placement }) => [instance, placement])),
  };
}

/** Turned instances are drawn as if they were not. */
const linesOf = ({ topology, edges, edgePoints }: Solid, instance: InstanceId | null, place: Vec3): Line[] =>
  edges.map(({ start, count }, index) => {
    const edge = topology.edges[index] as EdgeInfo;
    const points = Array.from({ length: count }, (_, step) => {
      const at = (start + step) * 3;
      return add(edgePoints.slice(at, at + 3) as Vec3, place);
    });
    const [from, to, origin] = [add(edge.start, place), add(edge.end, place), add(edge.origin, place)];
    return { instance, edge: { ...edge, start: from, end: to, origin }, points };
  });

/** Projected views lie in line with their parent, whatever their stored position says. */
export function drawnAt(drawing: Drawing, { position, kind }: DrawingView): Vec2 {
  const parent = kind.type === "projected" && drawing.views.find(({ id }) => id === kind.parent);
  if (!parent) return position;
  const [x, y] = drawnAt(drawing, parent);
  return kind.side === "left" || kind.side === "right" ? [position[0], y] : [x, position[1]];
}

const baseOf = (drawing: Drawing, view: DrawingView | undefined): DrawingView | undefined => {
  if (!view || view.kind.type === "base") return view;
  const { parent } = view.kind;
  return baseOf(drawing, drawing.views.find(({ id }) => id === parent));
};

interface Measured {
  centre: Vec2;
  lines: Line[];
  steps: Feature[];
  isExploded: boolean;
  toPaper(point: Vec3): Vec2;
  scale: number;
  units: DisplayUnits;
}

const APART = "this view shows the parts pulled apart; a view that is not exploded shows the distance between them";

const plain = (text: string): TextPiece => ({ type: "plain", text });

const signed = (value: number) => (value > 0 ? `+${value}` : `${value}`.replace("-", "−"));

/** A fit stands without its values, because only the engine has their table. */
function sizeWith(tolerance: DimensionTolerance | undefined, size: string): TextPiece[] {
  switch (tolerance?.type) {
    case undefined:
      return [plain(size)];
    case "both":
      return [plain(`${size} ±${tolerance.value}`)];
    case "limits":
      return [plain(size), { type: "stacked", upper: signed(tolerance.upper), lower: signed(tolerance.lower) }];
    case "fit":
      return [plain(`${size} ${tolerance.code}`)];
  }
}

/** What stands at a hole of a step, or just its size where no hole step drilled it. */
function calloutOf({ reference }: EdgeInfo, size: TextPiece[], { lines, steps, units }: Measured): TextPiece[][] {
  const step = steps.find(({ id }) => reference.name.startsWith(`${id}/`));
  if (step?.kind.type !== "hole") return [size];
  const { depth, style, thread } = step.kind;
  const count = lines.filter(({ edge }) => edge.reference.name.startsWith(`${step.id}/top/`)).length;
  const row = [
    ...(count > 1 ? [plain(`${count}×`)] : []),
    ...(thread ? [plain(thread)] : size),
    ...(depth.type === "blind" ? [plain(`↧${formatLength(depth.depth, units)}`)] : []),
  ];
  if (style.type !== "counterbore") return [row];
  return [row, [plain(`⌴ ⌀${formatLength(style.diameter, units)} ↧${formatLength(style.depth, units)}`)]];
}

const inOneLine = (rows: TextPiece[][]) =>
  rows.flat().map((piece) => (piece.type === "plain" ? piece.text : `${piece.upper}/${piece.lower}`)).join(" ");

function renderDimension({ id, kind, text_at, tolerance }: Dimension, measured: Measured): RenderedDimension {
  const { centre, lines, isExploded, toPaper, scale, units } = measured;
  const at: Vec2 = [centre[0] + text_at[0], centre[1] + text_at[1]];
  const find = ({ instance, shape }: DimensionTarget) =>
    lines.find((line) => line.instance === instance && line.edge.reference.name === shape.name)?.edge;
  const dangling = (reason: string): RenderedDimension => ({ id, text_at: at, outcome: { type: "dangling", reason } });
  const isGone = dangling("the edge it measures is gone");
  if (kind.type !== "linear" && kind.type !== "angle") {
    const edge = find(kind.edge);
    if (!edge?.radius) return isGone;
    const value = kind.type === "radial" ? edge.radius : edge.radius * 2;
    const size = sizeWith(tolerance, `${kind.type === "radial" ? "R" : "⌀"}${formatLength(value, units)}`);
    const rows = kind.type === "hole" ? calloutOf(edge, size, measured) : [size];
    const leader: [Vec2, Vec2] = [toPaper(edge.origin), at];
    return { id, text_at: at, outcome: { type: "value", value, text: inOneLine(rows), rows, lines: [leader], arrows: [] } };
  }
  const [a, b] = [find(kind.a), kind.b ? find(kind.b) : undefined];
  if (!a || (kind.b && !b)) return isGone;
  if (isExploded && kind.type === "linear" && kind.b && kind.a.instance !== kind.b.instance) return dangling(APART);
  const [start, end] = b ? [toPaper(a.origin), toPaper(b.origin)] : [toPaper(a.start), toPaper(a.end)];
  const value = Math.hypot(end[0] - start[0], end[1] - start[1]) / scale;
  const isLevel = Math.abs(end[0] - start[0]) >= Math.abs(end[1] - start[1]);
  const [from, to]: [Vec2, Vec2] = isLevel ? [[start[0], at[1] - 2.5], [end[0], at[1] - 2.5]] : [[at[0], start[1]], [at[0], end[1]]];
  const length = Math.hypot(to[0] - from[0], to[1] - from[1]) || 1;
  const along: Vec2 = [(to[0] - from[0]) / length, (to[1] - from[1]) / length];
  const rows = [sizeWith(tolerance, formatLength(value, units))];
  return {
    id,
    text_at: at,
    outcome: {
      type: "value",
      value,
      text: inOneLine(rows),
      rows,
      lines: [[from, to], [start, from], [end, to]],
      arrows: [[from, [-along[0], -along[1]]], [to, along]],
    },
  };
}
