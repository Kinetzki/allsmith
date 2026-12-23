import type {
  Dimension,
  DisplayUnits,
  Drawing,
  DrawingView,
  EdgeInfo,
  Part,
  RenderedDimension,
  RenderedSheet,
  RenderedView,
  ViewAxes,
} from "../shared/contract";
import { dot, type Vec2, type Vec3 } from "../shared/geometry/vector";
import { formatLength } from "../shared/units/length";
import { solidsOf } from "./solids";

const FROM_TOP: ViewAxes = { right: [1, 0, 0], up: [0, 1, 0] };
/** What first angle puts to the right of a top view: the model seen from its left. */
const FROM_LEFT: ViewAxes = { right: [0, 0, 1], up: [0, 1, 0] };

/** Draws parts as wireframes from above or from the left, which is all the demo needs. */
export function renderSheet(drawing: Drawing, parts: Part[], units: DisplayUnits): RenderedSheet {
  return {
    sheet: drawing.sheet,
    units,
    title_block: drawing.title_block,
    views: drawing.views.map((view) => renderView(drawing, view, parts, units)),
  };
}

function renderView(drawing: Drawing, view: DrawingView, parts: Part[], units: DisplayUnits): RenderedView {
  const { id, name, kind } = view;
  const position = drawnAt(drawing, view);
  const base = baseOf(drawing, view);
  if (base?.kind.type !== "base") {
    return { id, name, position, axes: null, outcome: { type: "failed", reason: "its parent view does not exist" } };
  }
  const axes = kind.type === "base" ? FROM_TOP : FROM_LEFT;
  const failed = (reason: string): RenderedView => ({ id, name, position, axes, outcome: { type: "failed", reason } });
  const { model } = base.kind;
  const part = model.type === "part" && parts.find((candidate) => candidate.id === model.id);
  if (!part) return failed("the part it shows was deleted");

  const project = (point: Vec3): Vec2 => [dot(point, axes.right), dot(point, axes.up)];
  const { scale } = drawing.sheet;
  const lines = solidsOf(part).flatMap(({ topology, edges, edgePoints }) =>
    edges.map(({ start, count }, index) => ({
      edge: topology.edges[index] as EdgeInfo,
      points: Array.from({ length: count }, (_, step) => {
        const at = (start + step) * 3;
        return project(edgePoints.slice(at, at + 3) as Vec3);
      }),
    })),
  );
  if (lines.length === 0) return failed("the part has no solid yet");
  const middle = (axis: 0 | 1) => {
    const values = lines.flatMap(({ points }) => points.map((point) => point[axis]));
    return (Math.min(...values) + Math.max(...values)) / 2;
  };
  const origin: Vec2 = [position[0] - middle(0) * scale, position[1] - middle(1) * scale];
  const onPaper = ([x, y]: Vec2): Vec2 => [origin[0] + x * scale, origin[1] + y * scale];
  const isRound = ({ edge }: (typeof lines)[number]) => edge.curve === "circle";
  const drawn = (which: typeof lines) => which.map(({ points }) => points.map(onPaper));
  return {
    id,
    name,
    position,
    axes,
    outcome: {
      type: "drawn",
      model_origin: origin,
      visible: drawn(kind.type === "base" ? lines : lines.filter((line) => !isRound(line))),
      hidden: drawn(kind.type === "base" ? [] : lines.filter(isRound)),
      cut_faces: [],
      hatch: [],
      dimensions: drawing.dimensions
        .filter((dimension) => dimension.view === id)
        .map((dimension) =>
          renderDimension(dimension, {
            centre: position,
            edges: lines.map(({ edge }) => edge),
            toPaper: (point) => onPaper(project(point)),
            scale,
            units,
          }),
        ),
      cutting_lines: [],
    },
  };
}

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
  edges: EdgeInfo[];
  toPaper(point: Vec3): Vec2;
  scale: number;
  units: DisplayUnits;
}

function renderDimension({ id, kind, text_at }: Dimension, { centre, edges, toPaper, scale, units }: Measured): RenderedDimension {
  const at: Vec2 = [centre[0] + text_at[0], centre[1] + text_at[1]];
  const find = (name: string) => edges.find(({ reference }) => reference.name === name);
  const dangling: RenderedDimension = { id, text_at: at, outcome: { type: "dangling", reason: "the edge it measures is gone" } };
  if (kind.type === "radial" || kind.type === "diameter") {
    const edge = find(kind.edge.shape.name);
    if (!edge?.radius) return dangling;
    const value = kind.type === "radial" ? edge.radius : edge.radius * 2;
    const text = `${kind.type === "radial" ? "R" : "⌀"}${formatLength(value, units)}`;
    return { id, text_at: at, outcome: { type: "value", value, text, lines: [[toPaper(edge.origin), at]], arrows: [] } };
  }
  const [a, b] = [find(kind.a.shape.name), kind.b ? find(kind.b.shape.name) : undefined];
  if (!a || (kind.b && !b)) return dangling;
  const [start, end] = b ? [toPaper(a.origin), toPaper(b.origin)] : [toPaper(a.start), toPaper(a.end)];
  const value = Math.hypot(end[0] - start[0], end[1] - start[1]) / scale;
  const isLevel = Math.abs(end[0] - start[0]) >= Math.abs(end[1] - start[1]);
  const [from, to]: [Vec2, Vec2] = isLevel ? [[start[0], at[1] - 2.5], [end[0], at[1] - 2.5]] : [[at[0], start[1]], [at[0], end[1]]];
  const length = Math.hypot(to[0] - from[0], to[1] - from[1]) || 1;
  const along: Vec2 = [(to[0] - from[0]) / length, (to[1] - from[1]) / length];
  return {
    id,
    text_at: at,
    outcome: {
      type: "value",
      value,
      text: formatLength(value, units),
      lines: [[from, to], [start, from], [end, to]],
      arrows: [[from, [-along[0], -along[1]]], [to, along]],
    },
  };
}
