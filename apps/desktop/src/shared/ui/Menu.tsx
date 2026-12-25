import { type KeyboardEvent, type ReactNode, useEffect, useRef, useState } from "react";

import { type MenuEntry, MenuList } from "./MenuList";

interface MenuProps {
  label: ReactNode;
  accessibleName: string;
  entries: MenuEntry[];
  className?: string;
  align?: "start" | "end";
  opens?: "down" | "up";
}

/** A button that opens a list of commands. */
export function Menu({ label, accessibleName, entries, className = "", align = "start", opens = "down" }: MenuProps) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!open) return;
    const closeOutside = (event: PointerEvent) => {
      if (!root.current?.contains(event.target as Node)) setOpen(false);
    };
    document.addEventListener("pointerdown", closeOutside, true);
    return () => document.removeEventListener("pointerdown", closeOutside, true);
  }, [open]);

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key !== "ArrowDown") return;
    event.preventDefault();
    setOpen(true);
  };

  return (
    <div className={`ui-menu ${className}`} ref={root}>
      <button
        type="button"
        ref={trigger}
        className="ui-menu-trigger"
        aria-label={accessibleName}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        onKeyDown={onKeyDown}
      >
        {label}
      </button>
      {open && (
        <MenuList
          accessibleName={accessibleName}
          entries={entries}
          className={`ui-menu-${align} ui-menu-${opens}`}
          onClose={(isLeaving) => {
            setOpen(false);
            if (!isLeaving) trigger.current?.focus();
          }}
        />
      )}
    </div>
  );
}
