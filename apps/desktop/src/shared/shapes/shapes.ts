import type { ComponentModel } from "../contract";

/** Without its folder. */
export const fileName = (file: string): string => file.split(/[\\/]/).at(-1) || file;

/** Where a 3D shape comes from, line by line. */
export function originOf({ origin }: ComponentModel): string[] {
  switch (origin?.type) {
    case undefined:
      return ["KiCad's"];
    case "similar":
      return [`KiCad's for a similar part${origin.instead_of && `, instead of ${fileName(origin.instead_of)}`}`];
    case "file": {
      const { source, license } = origin;
      return ["From a file", source && `Source: ${source}`, license && `License: ${license}`].filter(Boolean);
    }
  }
}
