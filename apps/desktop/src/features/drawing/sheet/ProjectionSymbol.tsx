import type { ProjectionAngle } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";
import { closedPathOf } from "./geometry";

const SMALL = 1.75;
const LARGE = 3.5;
const HALF_LENGTH = 3.5;
const SPREAD = 5.5;

/** The ISO 5456 sign, a cut cone and the view of its narrow end, where exports put it. */
export function ProjectionSymbol({ at: [x, y], size, angle }: { at: Vec2; size: number; angle: ProjectionAngle }) {
  const cone = angle === "first" ? -SPREAD : SPREAD;
  const [narrow, wide] = [cone - HALF_LENGTH, cone + HALF_LENGTH];
  return (
    <g transform={`translate(${x} ${y}) scale(${size})`}>
      <path d={closedPathOf([[[narrow, -SMALL], [wide, -LARGE], [wide, LARGE], [narrow, SMALL]]])} />
      <circle cx={-cone} r={SMALL} />
      <circle cx={-cone} r={LARGE} />
    </g>
  );
}
