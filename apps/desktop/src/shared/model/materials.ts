import { type Material, materials } from "../contract";

/** The one of the list that this is. None if somebody has entered another density for it. */
export const listedAs = ({ name, density }: Material) =>
  materials.find((listed) => listed.name === name && listed.density === density);
