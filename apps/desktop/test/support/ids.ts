const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const isRandom = (text: string) => UUID.test(text) && !text.startsWith("00000000-");

/**
 * Makes sent commands comparable: random ids become `#1`, `#2` in the order they appear, and
 * numbers lose the noise of the 32 bit camera matrix. The sample's own ids stay as they are.
 */
export function readable<T>(value: T): T {
  const names = new Map<string, string>();
  const read = (part: unknown): unknown => {
    if (typeof part === "number") return Number(part.toFixed(3)) + 0;
    if (typeof part === "string" && isRandom(part)) {
      const name = names.get(part) ?? `#${names.size + 1}`;
      names.set(part, name);
      return name;
    }
    if (Array.isArray(part)) return part.map(read);
    if (typeof part === "object" && part !== null) {
      return Object.fromEntries(Object.entries(part).map(([key, inner]) => [key, read(inner)]));
    }
    return part;
  };
  return read(value) as T;
}
