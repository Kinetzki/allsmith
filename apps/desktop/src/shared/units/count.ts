/** What there is of several things, such as `3 errors, 1 warning`. Leaves out what there is none of. */
export const countsInWords = (counts: [amount: number, noun: string][]): string =>
  counts
    .filter(([amount]) => amount > 0)
    .map(([amount, noun]) => `${amount} ${noun}${amount === 1 ? "" : "s"}`)
    .join(", ");

/** Such as `U3, C7 and 4 more`. Up to `most` names are given in full, because that is no longer. */
export function namesInWords(names: string[], most = 3): string {
  const named = names.length > most ? [...names.slice(0, most - 1), `${names.length - most + 1} more`] : names;
  return named.length > 1 ? `${named.slice(0, -1).join(", ")} and ${named.at(-1)}` : (named[0] ?? "");
}
