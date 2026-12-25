import type { SymbolUnit, UnitPlace } from "../../../shared/contract";
import { sum } from "../../../shared/flat/grid";
import { turned } from "../../../shared/flat/hold";
import type { Vec2 } from "../../../shared/geometry/vector";
import type { OpenPage } from "./open";

/** How a symbol stands on a page. */
export type Stand = Pick<UnitPlace, "at" | "turn" | "mirrored">;

/** A unit of a component, or a supply symbol, by its name in the picture. */
export interface Standing {
  item: string;
  stand: Stand;
  /** Missing when the project lacks the symbol. */
  unit: SymbolUnit | undefined;
  /** What the picture calls one of its pins. */
  pinName(number: string): string;
}

/** Where a place of a symbol lies on the page. As KiCad does it: turned first, then mirrored left to right. */
export function onPage({ at, turn, mirrored }: Stand, place: Vec2): Vec2 {
  const [x, y] = turned(place, turn);
  return sum(at, [mirrored ? -x : x, y]);
}

export function standingOn({ project, circuit, page }: OpenPage): Standing[] {
  const symbols = new Map(project.symbols.map((symbol) => [symbol.id, symbol]));
  const units = circuit.components.flatMap(({ id, symbol, units }) =>
    units.flatMap((stand): Standing[] => {
      if (stand.page !== page.id) return [];
      return [
        {
          item: `unit:${id}:${stand.unit}`,
          stand,
          unit: symbols.get(symbol)?.units[stand.unit - 1],
          pinName: (number) => `pin:${id}:${number}`,
        },
      ];
    }),
  );
  const supplies = page.supplies.map((supply): Standing => {
    const item = `supply:${supply.id}`;
    return { item, stand: supply, unit: symbols.get(supply.symbol)?.units[0], pinName: () => item };
  });
  return [...units, ...supplies];
}
