import type { CopperToOrder, OrderedCopper } from "../shared/contract";

export interface CopperOfSide extends OrderedCopper {
  /** Nothing for a board with two layers, where all copper is outside. */
  where: string;
}

export function sidesOf(copper: CopperToOrder | null): CopperOfSide[] {
  if (!copper) return [];
  const { outer, inner } = copper;
  return inner ? [{ ...outer, where: " outside" }, { ...inner, where: " inside" }] : [{ ...outer, where: "" }];
}

/** JLCPCB has some that is thick enough. */
export const isSold = ({ ounces }: CopperOfSide): boolean => ounces !== null;

/** Such as `1 oz copper outside and 0.5 oz inside`. */
export const copperInWords = (sides: CopperOfSide[], amountOf: (side: CopperOfSide) => string): string =>
  sides.map((side, index) => `${amountOf(side)}${index === 0 ? " copper" : ""}${side.where}`).join(" and ");

/** What to choose on JLCPCB's order page. */
export const weightsInWords = (sides: CopperOfSide[]): string =>
  copperInWords(sides.filter(isSold), ({ ounces }) => `${ounces}\u00a0oz`);
