/** Ids are made here so that several commands of one change can refer to each other. */
export const newId = (): string => crypto.randomUUID();
