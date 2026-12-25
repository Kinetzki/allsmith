/** The first name such as `Part 3` that nothing has yet. */
export function freeName(noun: string, existing: { name: string }[], from = 1): string {
  const used = new Set(existing.map(({ name }) => name));
  let number = from;
  while (used.has(`${noun} ${number}`)) number += 1;
  return `${noun} ${number}`;
}
