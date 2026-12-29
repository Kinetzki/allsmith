import type { CopperToOrder, OrderedCopper } from "../shared/contract";

export interface CopperOfSide extends OrderedCopper {
  /** Nothing for a board with two layers, where all copper is outside. */
  where: string;
}

export const sidesOf = ({ outer, inner }: CopperToOrder): CopperOfSide[] =>
  inner ? [{ ...outer, where: " outside" }, { ...inner, where: " inside" }] : [{ ...outer, where: "" }];

/** Such as `1 oz copper outside and 0.5 oz inside`. */
export const copperInWords = (sides: CopperOfSide[], amountOf: (side: CopperOfSide) => string): string =>
  sides.map((side, index) => `${amountOf(side)}${index === 0 ? " copper" : ""}${side.where}`).join(" and ");
