import type { NetClass, Rules } from "../../../shared/contract";

/** The class of all nets that are in no other one. */
export const DEFAULT_CLASS = "Default";

/** What the tracks and vias of a net start with, and the name of the class that says so. */
export function classOf({ classes, default: values }: Rules, net: string | null): { name: string; values: NetClass } {
  const named = classes.find(({ nets }) => net !== null && nets.includes(net));
  return named ? { name: named.name, values: named.class } : { name: DEFAULT_CLASS, values };
}
