import "./flat.css";

import { type ReactNode, useState } from "react";

import { clearItems, useItemSelection } from "../state/itemSelection";
import { type Fact, Facts, IconButton, LockedWhen, Section } from "../ui";
import { ComponentList, type ComponentListProps } from "./ComponentList";

/** So many of the selected things are described one by one. Nobody reads more. */
const MOST = 50;

/** What an item is, and what matters about it. */
export interface Details {
  title: string;
  facts: Fact[];
  /** Takes the place of the facts when only this is selected. */
  form?: ReactNode;
}

interface DetailsPanelProps
  extends Pick<ComponentListProps, "components" | "isLocked" | "placeAll" | "onChoose" | "onPlace"> {
  /** Reads what the picture calls by this name. Nothing when it is gone. */
  describe(item: string): Details | undefined;
  /** What can be changed about several things at once. */
  common?(items: string[]): ReactNode;
}

/** What is selected, or else the components to choose from. */
export function DetailsPanel({ describe, common, components, isLocked = false, ...actions }: DetailsPanelProps) {
  const selected = useItemSelection((state) => state.selected);
  const [filter, setFilter] = useState("");
  const found = selected.slice(0, MOST).flatMap((item) => {
    const details = describe(item);
    return details ? [{ item, ...details }] : [];
  });
  if (found.length === 0) {
    return <ComponentList {...{ components, isLocked, filter, ...actions }} onFilter={setFilter} />;
  }
  const isOne = selected.length === 1;
  const more = selected.length - MOST;
  return (
    <Section
      title={isOne ? "Selection" : `Selection (${selected.length})`}
      actions={<IconButton icon="close" label="Clear the selection" onClick={clearItems} />}
    >
      <LockedWhen isLocked={isLocked}>
        {!isOne && common?.(selected)}
        {found.map(({ item, title, facts, form }) => (
          <div key={item} className="fl-details">
            <h3>{title}</h3>
            {(isOne && form) || <Facts facts={facts} />}
          </div>
        ))}
      </LockedWhen>
      {more > 0 && <p className="ui-empty">And {more} more.</p>}
    </Section>
  );
}
