import { type RefObject, useEffect, useRef } from "react";

import { useDetailsRequests } from "../state/detailsRequest";

/** Whoever opens the details with the keyboard or a double click can type at once. */
export function useFocusWhenOpened(): RefObject<HTMLDivElement | null> {
  const requests = useDetailsRequests();
  const seen = useRef(requests);
  const panel = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (requests === seen.current) return;
    seen.current = requests;
    const first = panel.current?.querySelector<HTMLElement>(".fl-form :is(input, textarea, button)");
    first?.focus();
    if (first instanceof HTMLInputElement) first.select();
  }, [requests]);
  return panel;
}
