import type { Component, Footprint, Project } from "../../../shared/contract";
import { compareNames } from "../../../shared/flat/listing";

/** What the project's copy of a footprint is called. Those that come from no library have only a name. */
const nameOf = ({ source, name }: Footprint): string => source ?? name;

export const copyCalled = ({ footprints }: Project, name: string): Footprint | undefined =>
  footprints.find((footprint) => nameOf(footprint) === name);

/** Empty when the component has no footprint, or one that the project lacks. */
export function footprintOf({ footprints }: Project, { footprint }: Component): string {
  const copy = footprints.find(({ id }) => id === footprint);
  return copy ? nameOf(copy) : "";
}

/** Everything that the project has already. */
export const knownFootprints = ({ footprints }: Project): string[] =>
  [...new Set(footprints.map(nameOf))].toSorted(compareNames);

/** Whether it names a library as well, such as `Device:R`. The app understands no other names. */
export function isLibraryRef(text: string): boolean {
  const colon = text.indexOf(":");
  return colon > 0 && colon < text.length - 1;
}
