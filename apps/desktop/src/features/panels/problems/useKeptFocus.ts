import { type FocusEvent, type RefObject, useEffect, useRef } from "react";

import { focusRowAt, rowsAbove } from "./rows";

/**
 * Keeps the keyboard in a list that changes under the user. When the element with the focus goes away, the
 * row that has taken its place gets it.
 */
export function useKeptFocus(list: RefObject<HTMLElement | null>) {
  const held = useRef<{ element: Element; place: number } | null>(null);

  const hold = (element: Element) => {
    held.current = list.current && { element, place: rowsAbove(list.current, element) };
  };

  useEffect(() => {
    if (!list.current) return;
    const container = list.current;
    const observer = new MutationObserver(() => {
      if (!held.current) return;
      const { element, place } = held.current;
      if (element.isConnected) held.current.place = rowsAbove(container, element);
      else {
        held.current = null;
        if (document.activeElement === document.body) focusRowAt(container, place);
      }
    });
    observer.observe(container, { childList: true, subtree: true });
    return () => observer.disconnect();
  }, [list]);

  return {
    onFocus: ({ target }: FocusEvent) => hold(target),
    // Another window in front takes the focus only for a while, and the element stays the active one.
    onBlur: ({ target }: FocusEvent) => {
      if (document.activeElement !== target) held.current = null;
    },
  };
}
