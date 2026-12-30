import type { ReactNode } from "react";

import type { Command, Project } from "../../../shared/contract";
import { itemsOf, type ItemType, type ProjectItem } from "../../../shared/model/projectItems";
import { openDocument, useDocument } from "../../../shared/state/workspace";
import type { MenuEntry } from "../../../shared/ui";
import { KINDS } from "./kinds";
import { Row } from "./Row";

interface ItemListProps {
  project: Project;
  type: ItemType;
  change(command: Command): void;
  /** Always in sight at the end of a row. */
  mark?(item: ProjectItem, name: string): ReactNode;
  /** Below the name. */
  note?(item: ProjectItem): ReactNode;
  more?(item: ProjectItem): MenuEntry[] | undefined;
}

/** All of one kind. A click opens, but a simulation model has no view of its own. */
export function ItemList({ project, type, change, mark, note, more }: ItemListProps) {
  const current = useDocument();
  const { icon, rename, remove } = KINDS[type];
  const items = itemsOf(project, type);
  if (items.length === 0) return null;
  return (
    <ul className="pn-list">
      {items.map(({ id, name }) => (
        <Row
          key={id}
          icon={icon}
          name={name}
          isCurrent={current?.id === id}
          onSelect={type === "simulation_model" ? undefined : () => openDocument({ type, id })}
          onRename={rename && ((next) => change(rename(id, next)))}
          onDelete={() => change(remove(id))}
          mark={mark?.({ type, id }, name)}
          note={note?.({ type, id })}
          more={more?.({ type, id })}
        />
      ))}
    </ul>
  );
}
