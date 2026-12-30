import { type KeyboardEvent, useEffect, useRef } from "react";

export type MenuEntry =
  | {
      type: "item";
      label: string;
      shortcut?: string;
      disabled?: boolean;
      /** What is missing before it can be chosen, such as `needs 2 components`. */
      lack?: string | undefined;
      checked?: boolean;
      run(): void;
    }
  | { type: "separator" };

interface MenuListProps {
  accessibleName: string;
  entries: MenuEntry[];
  className?: string;
  /** Called before a command runs and for Escape, and with `isLeaving` when the user goes on with Tab. */
  onClose(isLeaving: boolean): void;
}

/** A list of commands that has the keyboard as long as it is open. */
export function MenuList({ accessibleName, entries, className = "", onClose }: MenuListProps) {
  const list = useRef<HTMLDivElement>(null);
  useEffect(() => items(list.current)[0]?.focus(), []);

  const onKeyDown = (event: KeyboardEvent) => {
    event.stopPropagation();
    if (event.key === "Escape") return onClose(false);
    if (event.key === "Tab") return onClose(true);
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step === undefined) return;
    event.preventDefault();
    const all = items(list.current);
    const current = all.indexOf(document.activeElement as HTMLButtonElement);
    all[(current + step + all.length) % all.length]?.focus();
  };

  return (
    <div ref={list} role="menu" aria-label={accessibleName} className={`ui-menu-list ${className}`} onKeyDown={onKeyDown}>
      {entries.map((entry, index) =>
        entry.type === "separator" ? (
          <hr key={index} />
        ) : (
          <button
            key={index}
            type="button"
            role={entry.checked === undefined ? "menuitem" : "menuitemcheckbox"}
            aria-checked={entry.checked}
            disabled={entry.disabled || entry.lack !== undefined}
            onClick={() => {
              onClose(false);
              entry.run();
            }}
          >
            <span>{entry.label}</span>
            {entry.shortcut && <kbd>{entry.shortcut}</kbd>}
            {entry.lack && <small>{entry.lack}</small>}
          </button>
        ),
      )}
    </div>
  );
}

const items = (root: HTMLElement | null) => [
  ...(root?.querySelectorAll<HTMLButtonElement>("[role^=menuitem]:not(:disabled)") ?? []),
];
