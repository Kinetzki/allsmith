/** Whether something is missing in what was entered: a shape that is not picked yet, or a number that cannot be read. */
export function hasGap(value: unknown): boolean {
  if (value === undefined || Number.isNaN(value)) return true;
  return typeof value === "object" && value !== null && Object.values(value).some(hasGap);
}

/** For a number input, which takes nothing for a number that is missing. */
export const readable = (value: number): number | undefined => (Number.isNaN(value) ? undefined : value);

export interface Refusal {
  /** What is wrong with a value of several parts. */
  error?: string | undefined;
  /** The part of it that the session refused, if it named one. */
  failedPart?: string | undefined;
}

/** An error stands at the parts that are missing, at the one that was refused, or else at the choice above them. */
export function placeError(value: object | null, { error, failedPart }: Refusal) {
  const parts = new Map<string, unknown>(Object.entries(value ?? {}).filter(([part]) => part !== "type"));
  const isAtPart = [...parts].some(([part, held]) => part === failedPart || hasGap(held));
  const at = (part: string, missing: string) =>
    error && hasGap(parts.get(part)) ? missing : part === failedPart ? error : undefined;
  return { choice: isAtPart ? undefined : error, at };
}
