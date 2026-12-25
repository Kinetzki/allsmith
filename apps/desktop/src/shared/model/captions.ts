import type { Caption, TextPlace } from "../contract";
import { LONGEST_NAME, LONGEST_TEXT } from "./limits";

/** What a component shows of itself, on pages and on boards. */
export const CAPTIONS: Caption[] = ["reference", "value"];

export const TITLES: Record<Caption, string> = { reference: "Reference", value: "Value" };

/** Where a symbol or footprint has the places of both, and also a component once they have been moved. */
export const PLACE_OF = { reference: "reference_text", value: "value_text" } as const;

export const LONGEST: Record<Caption, number> = { reference: LONGEST_NAME, value: LONGEST_TEXT };

/** Says something else. */
export const saying = (caption: Caption, words: string) =>
  caption === "reference" ? { reference: words } : { value: words };

/** Without a place, the text stands where the symbol or footprint has it. */
export const placedAt = (caption: Caption, place: TextPlace | null) =>
  caption === "reference" ? { reference_text: place } : { value_text: place };
