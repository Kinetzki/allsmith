import { refusal } from "./refusal";

export function find<T extends { id: string }>(items: T[], id: string): T {
  const item = items.find((candidate) => candidate.id === id);
  if (!item) throw refusal("NOT_FOUND", "That item no longer exists.", { id });
  return item;
}

export const without = <T extends { id: string }>(items: T[], ...ids: string[]): T[] =>
  items.filter((item) => !ids.includes(item.id));

/** Adds items. One whose id is there already takes the place of the old one. */
export const withAll = <T extends { id: string }>(items: T[], added: T[]): T[] => [
  ...new Map([...items, ...added].map((item) => [item.id, item])).values(),
];
