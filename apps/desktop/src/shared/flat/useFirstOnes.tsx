import { type ReactNode, useState } from "react";

import { Button } from "../ui";

/** Few components have more pins, and nobody reads all of those at once. */
const FIRST = 100;

interface FirstOnes<T> {
  shown: T[];
  rest: ReactNode;
  showAll(): void;
}

/** The first of many things, and a button for the rest. */
export function useFirstOnes<T>(all: T[], noun: string): FirstOnes<T> {
  const [hasAll, setAll] = useState(false);
  const showAll = () => setAll(true);
  if (hasAll || all.length <= FIRST) return { shown: all, rest: null, showAll };
  const rest = <Button onClick={showAll}>{`Show all ${all.length} ${noun}`}</Button>;
  return { shown: all.slice(0, FIRST), rest, showAll };
}
