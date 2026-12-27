import { useState } from "react";

import type { TestSetup } from "../../../shared/contract";
import { distinct } from "./measuring";

export type ListName = "sources" | "loads" | "measurements" | "currents";
export type Item<L extends ListName> = TestSetup[L][number];

/** No two items of a list have the same. For a recorded current it is the pin. */
export const nameOf = (item: Item<ListName>): string => (typeof item === "string" ? item : item.name);
export const namesIn = (setup: TestSetup, list: ListName): string[] => setup[list].map(nameOf);

/**
 * Where an item of a list is by now, which others can have changed since the user saw it. It is known by its name, and
 * after a new name by its place, unless another one that was there before has moved up to it.
 */
export function placeNow(name: string, seen: string[], now: string[]): number | undefined {
  const same = now.indexOf(name);
  if (same >= 0) return same;
  const at = seen.indexOf(name);
  const there = now[at];
  return there !== undefined && !seen.includes(there) ? at : undefined;
}

/** A key for each item. It keeps that under a new name, so that what is typed into its fields stays there. */
export function useKeys(names: string[]): string[] {
  const [known, setKnown] = useState({ names, keys: names });
  if (names.length === known.names.length && names.every((name, at) => name === known.names[at])) return known.keys;
  const keys: string[] = [];
  for (const name of names) {
    const before = placeNow(name, names, known.names);
    keys.push((before !== undefined && known.keys[before]) || distinct(name, [...known.keys, ...keys]));
  }
  setKnown({ names, keys });
  return keys;
}

/** The one thing in the form that is open: an item by its name, or without a name the question for a new one. */
export interface Opened {
  list: ListName;
  name: string | null;
}

/** What is open. An item stays so under a new name, until it is gone. */
export function useOpened(setup: TestSetup): [Opened | undefined, (next: Opened | undefined) => void] {
  const [known, setKnown] = useState<{ setup: TestSetup; opened: Opened | undefined }>({ setup, opened: undefined });
  const { opened } = known;
  if (known.setup !== setup) setKnown({ setup, opened: opened && followed(opened, known.setup, setup) });
  return [opened, (next) => setKnown((latest) => ({ ...latest, opened: next }))];
}

function followed(opened: Opened, before: TestSetup, now: TestSetup): Opened | undefined {
  const { list, name } = opened;
  if (name === null) return opened;
  const names = namesIn(now, list);
  const place = placeNow(name, namesIn(before, list), names);
  return place === undefined ? undefined : { list, name: names[place] ?? name };
}
