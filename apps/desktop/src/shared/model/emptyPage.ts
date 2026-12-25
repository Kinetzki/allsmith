import type { Page, Size } from "../contract";
import { newId } from "./ids";

const A4_WIDE: Size = [297, 210];

/** A page of a circuit on which nothing stands yet. */
export const emptyPage = (name: string, size: Size = A4_WIDE): Page => ({
  id: newId(),
  name,
  size,
  wires: [],
  labels: [],
  supplies: [],
  texts: [],
});
