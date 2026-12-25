import type { CircuitSymbol, Footprint, Pad, PadRow, Pin, PinRow, Size } from "../../../shared/contract";

/** One line of a table with pins or pads. */
export interface Row {
  /** Stays the same while the number is corrected. */
  key: string;
  /** As the picture calls it. */
  item: string;
  number: string;
  /** For screen readers, which hear one field at a time. */
  name: string;
}

export interface PinLine extends Row {
  pin: Pin;
  /** In which units it is drawn, from 1 on. */
  units: number[];
  /** The place where the symbol has it first. */
  at: [unit: number, place: number];
}

export interface PadLine extends Row {
  pad: Pad;
  /** Among all pads of the footprint. */
  index: number;
}

/** Each number once, although a symbol can show it in several places (A200). */
export function pinLines({ units }: CircuitSymbol): PinLine[] {
  const lines = new Map<string, PinLine>();
  units.forEach(({ pins }, unit) =>
    pins.forEach((pin, place) => {
      const { number } = pin;
      const known = lines.get(number);
      if (known) known.units = [...new Set([...known.units, unit + 1])];
      else {
        const key = `${unit}/${place}`;
        lines.set(number, { key, item: `pin:${number}`, number, name: `pin ${number}`, pin, units: [unit + 1], at: [unit, place] });
      }
    }),
  );
  return [...lines.values()];
}

/** Several pads can have the same number, and holes have none. */
export function padLines({ pads }: Footprint): PadLine[] {
  const first = new Map(pads.map(({ number }, index) => [number, index] as const).toReversed());
  const last = new Map(pads.map(({ number }, index) => [number, index] as const));
  return pads.map((pad, index) => {
    const { number } = pad;
    const place = `the ${ordinal(index + 1)} pad`;
    const isAlone = first.get(number) === last.get(number);
    const name = number === "" ? place : isAlone ? `pad ${number}` : `pad ${number}, ${place}`;
    return { key: String(index), item: `pad:${index}`, number, name, pad, index };
  });
}

export const pinRowOf = ({ number, name, kind }: Pin): PinRow => ({ number, name, kind });

export const padRowOf = (pad: Pad): PadRow => {
  const { number, at, angle, hole } = pad;
  return { number, at, size: sizeOf(pad), angle, hole };
};

export const sizeOf = ({ shape }: Pad): Size => (shape.type === "circle" ? [shape.diameter, shape.diameter] : shape.size);

const ENDINGS = new Map([["one", "st"], ["two", "nd"], ["few", "rd"]]);
const ordinals = new Intl.PluralRules("en", { type: "ordinal" });
const ordinal = (number: number): string => `${number}${ENDINGS.get(ordinals.select(number)) ?? "th"}`;
