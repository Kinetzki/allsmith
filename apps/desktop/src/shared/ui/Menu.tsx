import { type KeyboardEvent, type ReactNode, useEffect, useRef, useState } from "react";

import { type MenuEntry, MenuList } from "./MenuList";

interface MenuProps {
  label: ReactNode;
  accessibleName: string;
  entries: MenuEntry[];
  className?: string;
  align?: "start" | "end";
  opens?: "down" | "up";
  /** Beside other buttons, its own looks like one of them. */
  look?: "ui-menu-trigger" | "ui-tool-button" | "ui-icon-button";
  title?: string | undefined;
  disabled?: boolean | undefined;
}

/** A button that opens a list of commands. */
export function Menu(props: MenuProps) {
  const { label, accessibleName, entries, className = "", align = "start", opens = "down" } = props;
  const { look = "ui-menu-trigger", title, disabled = false } = props;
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
    // An open list has the keyboard itself, unless nothing in it can be chosen.
    if (event.key === "Escape" && open) {
      event.stopPropagation();
      setOpen(false);
    }
    if (event.key !== "ArrowDown") return;
    event.preventDefault();
    setOpen(true);
  };

  return (
    <div className={`ui-menu ${className}`} ref={root}>
      <button
        type="button"
        ref={trigger}
        className={look}
        title={title}
        disabled={disabled}
        aria-label={accessibleName}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        onKeyDown={onKeyDown}
      >
        {label}
      </button>
      {open && !disabled && (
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
