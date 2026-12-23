import type { ViewAxes, ViewKind } from "../../../shared/contract";
import { add, dot, scale, type Vec2, type Vec3 } from "../../../shared/geometry/vector";

/** The cutting line as drawn on the parent view, and where the section looks. */
export interface Cut {
  line: "vertical" | "horizontal";
  /** Model position of the line, along the view's right or up direction. */
  at: number;
  /** Look to the left or down instead of to the right or up. */
  isFlipped: boolean;
}

/** Material on the side that the normal points to is removed, so the normal faces the reader. */
export function sectionKind(parent: string, axes: ViewAxes, { line, at, isFlipped }: Cut): ViewKind {
  const across = acrossOf(line, axes);
  return {
    type: "section",
    parent,
    origin: clean(scale(across, at)),
    normal: clean(scale(across, isFlipped ? 1 : -1)),
  };
}

/** Reads the cut back from a stored section. Undefined when its plane is not square to the parent. */
export function cutOf(kind: Extract<ViewKind, { type: "section" }>, axes: ViewAxes): Cut | undefined {
  for (const line of ["vertical", "horizontal"] as const) {
    const across = acrossOf(line, axes);
    const facing = dot(kind.normal, across) / (Math.hypot(...kind.normal) || 1);
    if (Math.abs(facing) > 1 - 1e-9) return { line, at: dot(kind.origin, across), isFlipped: facing > 0 };
  }
  return undefined;
}

const acrossOf = (line: Cut["line"], { right, up }: ViewAxes): Vec3 => (line === "vertical" ? right : up);

/** Turns -0 into 0 so that stored files stay tidy. */
const clean = (vector: Vec3): Vec3 => add(vector, [0, 0, 0]);

export const cutPosition = (line: Cut["line"], inView: Vec2): number => inView[line === "vertical" ? 0 : 1];
