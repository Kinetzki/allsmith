import { type KeyboardEvent, type ReactNode, useState } from "react";

import { Icon } from "../../../shared/icons/Icon";
import type { IconName } from "../../../shared/icons/paths";
import { DeleteButton, IconButton, Menu, type MenuEntry, RenameInput } from "../../../shared/ui";

interface RowAction {
  icon: IconName;
  label: string;
  run(): void;
}

interface RowProps {
  icon: IconName;
  name: string;
  isCurrent: boolean;
  tone?: "failed" | "skipped" | "off" | undefined;
  note?: ReactNode;
  onSelect?: (() => void) | undefined;
  onOpen?: (() => void) | undefined;
  onRename?: ((name: string) => void) | undefined;
  onDelete(): void;
  actions?: RowAction[];
  /** What is done with it less often. */
  more?: MenuEntry[] | undefined;
  /** Always in sight at the end of the row. */
  mark?: ReactNode;
}

/** One named thing in a list: click selects, double click or Enter opens, F2 renames, Delete deletes. */
export function Row(props: RowProps) {
  const { icon, name, isCurrent, tone, note, onSelect, onOpen, onRename, onDelete, actions = [], more, mark } = props;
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
          <DeleteButton label={`Delete ${name}`} onDelete={onDelete} />
          {more && (
            <Menu accessibleName={`More for ${name}`} label={<Icon name="more" />} look="ui-icon-button" align="end" entries={more} />
          )}
        </span>
        {mark}
      </div>
      {note && <div className="pn-note">{note}</div>}
    </li>
  );
}

function focusRow(from: HTMLElement, step: number): void {
  const rows = [...(from.closest("ul")?.querySelectorAll<HTMLElement>(".pn-row") ?? [])];
  rows[rows.indexOf(from) + step]?.focus();
}
