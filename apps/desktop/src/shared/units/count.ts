/** What there is of several things, such as `3 errors, 1 warning`. Leaves out what there is none of. */
export const countsInWords = (counts: [amount: number, noun: string][]): string =>
  counts
    .filter(([amount]) => amount > 0)
    .map(([amount, noun]) => `${amount} ${noun}${amount === 1 ? "" : "s"}`)
    .join(", ");

/** So many names are given before the rest is only counted. */
const MOST_NAMED = 2;

/** Such as `U3, C7 and 4 more`. Three names are given in full, because that is no longer. */
export function namesInWords(names: string[]): string {
  const named = names.length > MOST_NAMED + 1 ? [...names.slice(0, MOST_NAMED), `${names.length - MOST_NAMED} more`] : names;
  return named.length > 1 ? `${named.slice(0, -1).join(", ")} and ${named.at(-1)}` : (named[0] ?? "");
}
