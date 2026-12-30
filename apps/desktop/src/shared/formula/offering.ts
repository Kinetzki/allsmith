import type { NamedNumber } from "../contract";
import type { Numbers } from "./workOut";

/** The part of a text that a name takes the place of. */
export interface Word {
  from: number;
  to: number;
  /** What stands before the caret. */
  typed: string;
}

const MOST = 8;

/** The word at the caret, or the empty place right behind the beginning of the formula. */
export function wordAt(text: string, start: number, caret: number): Word | undefined {
  const before = text.slice(start, caret);
  const [typed = ""] = /\p{Alphabetic}[\p{Alphabetic}\d_]*$/u.exec(before) ?? [];
  const ahead = before.slice(0, before.length - typed.length);
  if (typed === "" && ahead.trim() !== "") return undefined;
  // Letters right behind a digit are a unit.
  if (/[\d.]$/.test(ahead)) return undefined;
  const [rest = ""] = /^[\p{Alphabetic}\d_]*/u.exec(text.slice(caret)) ?? [];
  return { from: caret - typed.length, to: caret + rest.length, typed };
}

/** The numbers whose name has the word in it, first those that begin with it. */
export function offered(numbers: Numbers, { typed }: Word): NamedNumber[] {
  const wanted = typed.toLowerCase();
  const isBeginning = ({ name }: NamedNumber) => name.toLowerCase().startsWith(wanted);
  const fitting = numbers.filter(({ name }) => name.toLowerCase().includes(wanted));
  const [only, second] = fitting;
  if (only?.name === typed && !second) return [];
  return [...fitting.filter(isBeginning), ...fitting.filter((number) => !isBeginning(number))].slice(0, MOST);
}
