/** What all of them are, or nothing when they differ. */
export const commonTo = <T extends string | number | boolean | null>(values: T[]): T | undefined =>
  new Set(values).size > 1 ? undefined : values[0];
