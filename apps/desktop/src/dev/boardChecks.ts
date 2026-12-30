import type { Area, BoardOutline, NetClass, Openings, Point, Project, Rules, SessionError } from "../shared/contract";
import { figuresOf } from "./boardOutline";
import { find } from "./lists";

type Refuse = (field: string, reason: string) => SessionError;

/** The same reasons as in the app, as far as somebody can come across them in the setup of a board. */
export function checkRules({ minimum, default: values, classes, warmer_by }: Rules, refuse: Refuse): void {
  for (const [field, value] of Object.entries(minimum)) {
    if (field !== "spokes") checkRule(`rules.minimum.${field}`, value, refuse);
  }
  if (minimum.spokes > 99) throw refuse("rules.minimum.spokes", "must be at most 99");
  if (warmer_by !== undefined && (warmer_by < 10 || warmer_by > 100)) {
    throw refuse("rules.warmer_by", "must be from 10 to 100 K");
  }
  checkClass("rules.default", values, refuse);
  const [names, nets] = [new Set<string>(), new Set<string>()];
  classes.forEach((named, index) => {
    const path = `rules.classes[${index}]`;
    if (!named.name.trim()) throw refuse(`${path}.name`, "must not be empty");
    checkClass(`${path}.class`, named.class, refuse);
    if (named.name === "Default") throw refuse(`${path}.name`, "is the class of all nets that are in no other one");
    if (names.has(named.name)) throw refuse(`${path}.name`, "is already the name of a class");
    names.add(named.name);
    for (const net of named.nets) {
      if (!net.trim()) throw refuse(`${path}.nets`, "must not be empty");
      if (nets.has(net)) throw refuse(`${path}.nets`, `${net} is already in a class`);
      nets.add(net);
    }
  });
}

function checkClass(path: string, values: NetClass, refuse: Refuse): void {
  checkRule(`${path}.clearance`, values.clearance, refuse);
  checkSize(`${path}.track_width`, values.track_width, 100, refuse);
  checkSize(`${path}.via_diameter`, values.via_diameter, 100, refuse);
  checkSize(`${path}.via_hole`, values.via_hole, 1000, refuse);
  if (values.via_hole >= values.via_diameter) throw refuse(`${path}.via_hole`, "must be smaller than the via");
  const { current = 1 } = values;
  if (current <= 0 || current > 100) throw refuse(`${path}.current`, "must be above 0 and at most 100 A");
}

const checkRule = (path: string, value: number, refuse: Refuse): void => checkZeroOrMore(path, value, 100, refuse);

export function checkOpenings({ mask_margin, paste_margin }: Openings, refuse: Refuse): void {
  for (const [field, value] of Object.entries({ mask_margin, paste_margin })) {
    if (Math.abs(value) > 1000) throw refuse(`openings.${field}`, "must be from -1000 to 1000 mm");
  }
}

/** In millimetres. */
export function checkSize(path: string, value: number, limit: number, refuse: Refuse): void {
  if (value <= 0 || value > limit) throw refuse(path, `must be above 0 and at most ${limit} mm`);
}

export function checkZeroOrMore(path: string, value: number, limit: number, refuse: Refuse): void {
  if (value < 0 || value > limit) throw refuse(path, `must be from 0 to ${limit} mm`);
}

export function checkOutline(outline: BoardOutline, refuse: Refuse, project: Project): void {
  if (outline.type === "none") return;
  if (outline.type === "sketch") return checkFollowed(outline, refuse, project);
  if (outline.shapes.length === 0) throw refuse("outline.shapes", "must not be empty");
  outline.shapes.forEach((shape, index) => {
    if (shape.type === "polygon" && !hasSurface(shape.points)) {
      throw refuse(`outline.shapes[${index}].type`, "has no surface");
    }
  });
}

/** The app looks closer. This tells a sketch without lines from one with several figures, and both from a good one. */
function checkFollowed(outline: Extract<BoardOutline, { type: "sketch" }>, refuse: Refuse, project: Project): void {
  const part = find(project.parts, outline.part);
  if (find(part.features, outline.sketch).kind.type !== "sketch") throw refuse("outline.sketch", "must be a sketch");
  const [edge, ...others] = figuresOf(outline, project);
  if (!edge) throw refuse("outline", "the sketch has no closed outline");
  const { min, max } = edge.extent;
  const beside = others.find(({ extent }) => extent.min[0] >= max[0] || extent.max[0] <= min[0]);
  if (!beside) return;
  const [x, y] = beside.extent.min.map((value) => value.toFixed(3));
  throw refuse("outline", `the sketch has more than one outline; another one is at (${x}, ${y})`);
}

export function checkArea(area: Area, path: string, refuse: Refuse): void {
  if ([area.outline, ...area.cutouts].some((ring) => ring.length < 3)) {
    throw refuse(`${path}.outline`, "needs at least 3 points");
  }
  if (!area.layers.some((layer) => layer.endsWith(".Cu"))) throw refuse(`${path}.layers`, "must name a copper layer");
  if (area.kind.type === "keepout") return;
  const { clearance, min_width, spoke_gap, spoke_width } = area.kind.fill;
  for (const [field, value] of Object.entries({ clearance, min_width, spoke_gap, spoke_width })) {
    checkRule(`${path}.kind.fill.${field}`, value, refuse);
  }
}

/** Whether the corners do not all lie on one line. */
export function hasSurface([first, ...others]: Point[]): boolean {
  if (!first) return false;
  const ways = others.map(([x, y]) => [x - first[0], y - first[1]] as const);
  return ways.some(([ax, ay]) => ways.some(([bx, by]) => ax * by !== ay * bx));
}
