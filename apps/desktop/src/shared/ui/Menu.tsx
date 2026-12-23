import { type KeyboardEvent, type ReactNode, useEffect, useRef, useState } from "react";

export type MenuEntry =
  | { type: "item"; label: string; shortcut?: string; disabled?: boolean; checked?: boolean; run(): void }
  | { type: "separator" };

interface MenuProps {
  label: ReactNode;
  accessibleName: string;
  entries: MenuEntry[];
  className?: string;
  align?: "start" | "end";
}

/** A button that opens a list of commands. */
export function Menu({ label, accessibleName, entries, className = "", align = "start" }: MenuProps) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!open) return;
    items(root.current)[0]?.focus();
    const closeOutside = (event: PointerEvent) => {
      if (!root.current?.contains(event.target as Node)) setOpen(false);
    };
    document.addEventListener("pointerdown", closeOutside, true);
    return () => document.removeEventListener("pointerdown", closeOutside, true);
  }, [open]);

  const close = () => {
    setOpen(false);
    trigger.current?.focus();
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (!open) {
      if (event.key === "ArrowDown") {
        event.preventDefault();
        setOpen(true);
      }
      return;
    }
    event.stopPropagation();
    if (event.key === "Escape") return close();
    if (event.key === "Tab") return setOpen(false);
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step === undefined) return;
    event.preventDefault();
    const all = items(root.current);
    const current = all.indexOf(document.activeElement as HTMLButtonElement);
    all[(current + step + all.length) % all.length]?.focus();
  };

  return (
    <div className={`ui-menu ${className}`} ref={root} onKeyDown={onKeyDown}>
      <button
        type="button"
        ref={trigger}
        className="ui-menu-trigger"
        aria-label={accessibleName}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        {label}
      </button>
      {open && (
        <div role="menu" aria-label={accessibleName} className={`ui-menu-list ui-menu-${align}`}>
          {entries.map((entry, index) =>
            entry.type === "separator" ? (
              <hr key={index} />
            ) : (
              <button
                key={entry.label}
                type="button"
                role={entry.checked === undefined ? "menuitem" : "menuitemcheckbox"}
                aria-checked={entry.checked}
                disabled={entry.disabled}
                onClick={() => {
                  close();
                  entry.run();
                }}
              >
                <span>{entry.label}</span>
                {entry.shortcut && <kbd>{entry.shortcut}</kbd>}
              </button>
            ),
          )}
        </div>
      )}
    </div>
  );
}

const items = (root: HTMLElement | null) => [
  ...(root?.querySelectorAll<HTMLButtonElement>("[role^=menuitem]:not(:disabled)") ?? []),
];
