import type { LibraryRef } from "../contract";

/** Without the library in front, as people call it: `R` for `Device:R`. */
export const titleOf = (name: LibraryRef): string => name.slice(name.indexOf(":") + 1);

/** The library of all parts that the user made or imported, in the project and in their own library. */
export const OWN = "Own:";
export const isOwn = (name: LibraryRef): boolean => name.startsWith(OWN);
