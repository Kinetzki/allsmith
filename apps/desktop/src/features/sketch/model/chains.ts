import type { EntityId } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";
import type { Figure, LineShape, RoundShape } from "./figure";

interface Chain {
  /** One after the other. */
  curves: EntityId[];
  isClosed: boolean;
}

type Curve = LineShape | RoundShape;

/** Ends within a ten-thousandth of a millimetre lie at the same place. */
const placeOf = ([x, y]: Vec2): string => `${Math.round(x * 1e4)} ${Math.round(y * 1e4)}`;

/** The curve with all that go on from it, up to where they end or branch. */
export function chainAt({ shapes, byId }: Figure, id: EntityId): Chain {
  const first = byId.get(id);
  if (first?.type === "circle") return { curves: [id], isClosed: true };
  if (!first || first.type === "point") return { curves: [], isClosed: false };

  const endsOf = (curve: Curve): string[] => {
    const ends = curve.type === "line" ? [curve.start, curve.end] : curve.ends;
    return ends.flatMap((end) => {
      const point = byId.get(end);
      return point?.type === "point" ? [placeOf(point.at)] : [];
    });
  };
  const meeting = new Map<string, Curve[]>();
  for (const curve of shapes) {
    if (curve.type === "point" || curve.construction !== first.construction) continue;
    for (const end of endsOf(curve)) meeting.set(end, [...(meeting.get(end) ?? []), curve]);
  }

  const goOn = (from: string | undefined): Chain => {
    const curves: EntityId[] = [];
    let last: Curve = first;
    for (let at = from; at !== undefined; ) {
      const here = meeting.get(at) ?? [];
      const next = here.length === 2 ? here.find((curve) => curve !== last) : undefined;
      if (!next) break;
      if (next === first) return { curves, isClosed: true };
      curves.push(next.id);
      at = endsOf(next).find((end) => end !== at);
      last = next;
    }
    return { curves, isClosed: false };
  };

  const [start, end] = endsOf(first);
  const after = goOn(end);
  if (after.isClosed) return { curves: [id, ...after.curves], isClosed: true };
  return { curves: [...goOn(start).curves.reverse(), id, ...after.curves], isClosed: false };
}
