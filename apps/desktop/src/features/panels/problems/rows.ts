/** The button of every row, from top to bottom. What else a row offers lies deeper in it. */
const rowsIn = (list: Element): HTMLElement[] => [...list.querySelectorAll<HTMLElement>("li > button")];

/** Moves the focus from one row to the next, also from rule to rule. Tells whether it was on a row at all. */
export function leaveRow(list: Element, row: Element, step: number): boolean {
  const rows = rowsIn(list);
  const place = rows.findIndex((candidate) => candidate === row);
  if (place < 0) return false;
  rows[place + step]?.focus();
  return true;
}

/** How many rows stand above an element, without the one that it is in. */
export const rowsAbove = (list: Element, element: Element): number =>
  [...list.querySelectorAll("li")].filter(
    (row) => !row.contains(element) && row.compareDocumentPosition(element) & Node.DOCUMENT_POSITION_FOLLOWING,
  ).length;

/** Focuses the row at this place, or else the last one, or else the list itself. */
export function focusRowAt(list: HTMLElement, place: number): void {
  const rows = rowsIn(list);
  (rows[Math.min(place, rows.length - 1)] ?? list).focus();
}
