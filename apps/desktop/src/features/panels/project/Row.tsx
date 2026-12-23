import { type KeyboardEvent, type ReactNode, useState } from "react";

import { Icon } from "../../../shared/icons/Icon";
import type { IconName } from "../../../shared/icons/paths";
import { IconButton } from "../../../shared/ui";

interface RowAction {
  icon: IconName;
  label: string;
  run(): void;
}

interface RowProps {
  icon: IconName;
  name: string;
  isCurrent: boolean;
  tone?: "failed" | "skipped" | undefined;
  note?: ReactNode;
  onSelect(): void;
  onOpen?: (() => void) | undefined;
  onRename?(name: string): void;
  onDelete(): void;
  actions?: RowAction[];
}

/** One named thing in a list: click selects, double click or Enter opens, F2 renames, Delete deletes. */
export function Row({ icon, name, isCurrent, tone, note, onSelect, onOpen, onRename, onDelete, actions = [] }: RowProps) {
  const [isRenaming, setRenaming] = useState(false);

  if (isRenaming && onRename) {
    return (
      <li className="pn-item">
        <RenameInput
          name={name}
          onDone={(next) => {
            setRenaming(false);
            if (next) onRename(next);
          }}
        />
      </li>
    );
  }

  const onKeyDown = (event: KeyboardEvent<HTMLButtonElement>) => {
    const run = {
      F2: onRename && (() => setRenaming(true)),
      Delete: onDelete,
      Enter: onOpen,
      ArrowDown: () => focusRow(event.currentTarget, 1),
      ArrowUp: () => focusRow(event.currentTarget, -1),
    }[event.key];
    if (!run) return;
    event.preventDefault();
    event.stopPropagation();
    run();
  };

  return (
    <li className={`pn-item ${tone ? `pn-${tone}` : ""}`}>
      <div className="pn-line">
        <button
          type="button"
          className="pn-row"
          aria-current={isCurrent}
          onClick={onSelect}
          onDoubleClick={onOpen}
          onKeyDown={onKeyDown}
        >
          <Icon name={icon} />
          <span>{name}</span>
        </button>
        <span className="pn-actions">
          {actions.map(({ icon: actionIcon, label, run }) => (
            <IconButton key={label} icon={actionIcon} label={`${label} ${name}`} onClick={run} />
          ))}
          {onRename && <IconButton icon="edit" label={`Rename ${name}`} onClick={() => setRenaming(true)} />}
          <IconButton icon="delete" label={`Delete ${name}`} onClick={onDelete} />
        </span>
      </div>
      {note && <div className="pn-note">{note}</div>}
    </li>
  );
}

/** Gives the new name, or null when it stays. */
export function RenameInput({ name, onDone }: { name: string; onDone(name: string | null): void }) {
  const [text, setText] = useState(name);
  const finish = () => onDone(text.trim() && text.trim() !== name ? text.trim() : null);
  return (
    <input
      className="ui-text-input"
      aria-label={`New name for ${name}`}
      autoFocus
      spellCheck={false}
      value={text}
      onFocus={(event) => event.currentTarget.select()}
      onChange={(event) => setText(event.currentTarget.value)}
      onBlur={finish}
      onKeyDown={(event) => {
        event.stopPropagation();
        if (event.key === "Enter") finish();
        if (event.key === "Escape") onDone(null);
      }}
    />
  );
}

function focusRow(from: HTMLElement, step: number): void {
  const rows = [...(from.closest("ul")?.querySelectorAll<HTMLElement>(".pn-row") ?? [])];
  rows[rows.indexOf(from) + step]?.focus();
}
