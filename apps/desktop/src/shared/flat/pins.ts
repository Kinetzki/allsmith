import type { Circuit, ComponentId, Project } from "../contract";

interface CircuitPin {
  component: ComponentId;
  /** Such as `U1.3`. */
  name: string;
  /** What the picture of a page calls it. */
  item: string;
}

/** Every pin that is drawn in a circuit. */
export function pinsIn({ symbols }: Project, { components }: Circuit): CircuitPin[] {
  return components.flatMap(({ id, reference, symbol: used, units }) => {
    const symbol = symbols.find((one) => one.id === used);
    const drawn = units.flatMap(({ unit }) => symbol?.units[unit - 1]?.pins ?? []);
    return drawn.map(({ number }) => ({ component: id, name: `${reference}.${number}`, item: `pin:${id}:${number}` }));
  });
}
