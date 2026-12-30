import { type FocusEvent, type KeyboardEvent, type PointerEvent, useEffect, useRef, useState } from "react";

import { isPicture } from "../../shared/renderer/overPicture";

/** In milliseconds. The pointer crosses other lines on its way out of the list, and an arrow key that is held down too. */
export const REST = 120;

/** The line of a list on which the pointer or the keyboard has rested, until it rests on another one. */
export function usePointedLine(first?: string) {
  const [pointed, setPointed] = useState(first);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const isByPointer = useRef(false);
  /** Whether the pointer has come to a line and not moved there yet. */
  const isArriving = useRef(false);
  useEffect(() => () => clearTimeout(timer.current), []);

  const restOn = (line: string, byPointer: boolean) => {
    clearTimeout(timer.current);
    isByPointer.current = byPointer;
    timer.current = setTimeout(() => setPointed(line), REST);
  };
  const pointing = (line: string) => ({
    // A drag that turns the model can end on a line, which is not pointed at by that.
    onPointerEnter: ({ relatedTarget }: PointerEvent) => {
      isArriving.current = !isPicture(relatedTarget);
    },
    // Not before it moves, because lines also come to a pointer at rest, such as when the list scrolls.
    onPointerMove: () => {
      if (isArriving.current) restOn(line, true);
      isArriving.current = false;
    },
    onPointerLeave: () => {
      if (isByPointer.current) clearTimeout(timer.current);
    },
    // It comes from nowhere when the whole window gets it back.
    onFocus: ({ relatedTarget }: FocusEvent) => {
      if (relatedTarget) restOn(line, false);
    },
  });
  return { pointed, pointing };
}

/** The arrow keys go from tick to tick. Tab stops only at the marked line, so that its model is still shown after it. */
export function goThroughLines(event: KeyboardEvent<HTMLElement>): void {
  const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
  if (!step) return;
  event.preventDefault();
  const ticks = [...event.currentTarget.querySelectorAll<HTMLElement>("input:enabled")];
  const place = ticks.findIndex((tick) => tick.closest("li")?.contains(event.target as Element));
  ticks[place + step]?.focus();
}
