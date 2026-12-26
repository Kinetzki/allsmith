import { type ReactNode, useMemo, useState } from "react";

import { Button, Section } from "../ui";
import { inOrder, type ListedComponent, matching } from "./listing";

/** More would only slow the window down, since nobody reads that far. */
const MOST = 200;

interface ComponentListProps {
  components: ListedComponent[];
  /** Whether nothing can be changed at the moment. */
  isLocked: boolean;
  /** Whether it is selected in the picture. */
  isSelected(id: string): boolean;
  onChoose(id: string): void;
  /** Takes one that waits for a place into the hand. */
  onPlace?: ((id: string) => void) | undefined;
  /** Beside the heading of those that wait for a place, such as a button for all of them. */
  placeAll?: ReactNode;
}

/** All components of a circuit or board, to find one of them in the picture. */
export function ComponentList({ components, onPlace, placeAll, ...rest }: ComponentListProps) {
  const [filter, setFilter] = useState("");
  const sorted = useMemo(() => inOrder(components), [components]);
  const found = matching(sorted, filter);
  const waiting = found.filter(({ isWaiting }) => isWaiting);
  const others = found.filter(({ isWaiting }) => !isWaiting);
  return (
    <Section title={`Components (${components.length})`}>
      {components.length === 0 ? (
        <p className="ui-empty">There are no components yet.</p>
      ) : (
        <div className="fl-filter">
          <input
            type="text"
            className="ui-text-input"
            aria-label="Filter the components"
            placeholder="Reference or value"
            autoComplete="off"
            spellCheck={false}
            value={filter}
            onChange={(event) => setFilter(event.currentTarget.value)}
          />
        </div>
      )}
      {components.length > 0 && found.length === 0 && <p className="ui-empty">No component matches this.</p>}
      {waiting.length > 0 && (
        <>
          <div className="fl-waiting">
            <h3 className="fl-group">Not placed yet ({waiting.length})</h3>
            {placeAll}
          </div>
          <Rows components={waiting} onPlace={onPlace} {...rest} />
          {others.length > 0 && <h3 className="fl-group">On the board ({others.length})</h3>}
        </>
      )}
      <Rows components={others} {...rest} />
    </Section>
  );
}

type RowsProps = Omit<ComponentListProps, "placeAll">;

function Rows({ components, isLocked, isSelected, onChoose, onPlace }: RowsProps) {
  const more = components.length - MOST;
  return (
    <>
      <ul className="fl-components">
        {components.slice(0, MOST).map(({ id, reference, value, obstacle, lack }) => (
          <li key={id}>
            <button
              type="button"
              aria-current={isSelected(id)}
              disabled={obstacle !== undefined}
              title={obstacle}
              onClick={() => onChoose(id)}
            >
              <span className="fl-reference">{reference || "No reference"}</span> <span>{value}</span>
            </button>
            {onPlace && (
              <Button
                aria-label={`Place ${reference}`}
                disabled={isLocked || lack !== undefined}
                title={lack}
                onClick={() => onPlace(id)}
              >
                Place
              </Button>
            )}
          </li>
        ))}
      </ul>
      {more > 0 && <p className="ui-empty">{more} more. Type above to find them.</p>}
    </>
  );
}
