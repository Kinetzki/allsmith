import { useEffect, useRef } from "react";

/** Keys such as `l`, `Escape`, `ctrl+z` or `ctrl+shift+z`. Returning `false` lets the key pass on. */
export type Shortcuts = Record<string, (event: KeyboardEvent) => unknown>;

function shortcutOf(event: KeyboardEvent): string {
  const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
  const modifiers = [(event.ctrlKey || event.metaKey) && "ctrl", event.altKey && "alt", event.shiftKey && "shift"];
  return [...modifiers.filter(Boolean), key].join("+");
}

export const isTyping = (target: EventTarget | null) =>
  target instanceof HTMLElement &&
  target.closest("input:not([type=checkbox], [type=range]), select, textarea") !== null;

/** Listens in the whole window while mounted, but not while the user types or a dialog is open. */
export function useShortcuts(shortcuts: Shortcuts): void {
  const latest = useRef(shortcuts);
  useEffect(() => {
    latest.current = shortcuts;
  });
  useEffect(() => {
    const handle = (event: KeyboardEvent) => {
      if (event.defaultPrevented || document.querySelector("dialog[open]")) return;
      if (isTyping(event.target) && !(event.ctrlKey && event.key.toLowerCase() === "s")) return;
      const run = latest.current[shortcutOf(event)];
      if (run && run(event) !== false) event.preventDefault();
    };
    window.addEventListener("keydown", handle);
    return () => window.removeEventListener("keydown", handle);
  }, []);
}
