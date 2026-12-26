import "./flat.css";

import type { ReactNode } from "react";

import { clearItems, useItemSelection } from "../state/itemSelection";
import { type Fact, Facts, IconButton, LockedWhen, Section } from "../ui";

/** So many of the selected things are described one by one. Nobody reads more. */
const MOST = 50;

/** What an item is, and what matters about it. */
export interface Details {
  title: string;
  facts: Fact[];
  /** Takes the place of the facts when only this is selected. */
  form?: ReactNode;
}

interface DetailsPanelProps {
  /** Reads what the picture calls by this name. Nothing when it is gone. */
  describe(item: string): Details | undefined;
  /** What can be changed about several things at once. */
  common?(items: string[]): ReactNode;
  /** Whether nothing can be changed at the moment. */
  isLocked: boolean;
}

/** What is selected in the picture. */
export function DetailsPanel({ describe, common, isLocked }: DetailsPanelProps) {
  const selected = useItemSelection((state) => state.selected);
  const found = selected.slice(0, MOST).flatMap((item) => {
    const details = describe(item);
    return details ? [{ item, ...details }] : [];
  });
  if (found.length === 0) {
    return <p className="fl-nothing">Select something in the picture or in the list on the left to see its details.</p>;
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
