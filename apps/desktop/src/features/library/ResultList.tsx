import { type UIEvent, useEffect, useRef } from "react";

import type { LibraryEntry, PartKind } from "../../shared/contract";
import { isOwn } from "../../shared/model/libraryNames";
import { countsInWords } from "../../shared/units/count";

interface ResultListProps {
  id: string;
  kind: PartKind;
  entries: LibraryEntry[];
  /** Which of them the user is at. */
  position: number;
  onMove(position: number): void;
  onTake(): void;
  /** The last ones come into sight. */
  onEnd(): void;
}

/** So close to its end, in pixels, a list is about to show the last results. */
const NEAR = 200;

export const optionId = (list: string, position: number): string => `${list}-${position}`;

/** What was found. The search field keeps the focus, so that one can go on typing at any time. */
export function ResultList({ id, kind, entries, position, onMove, onTake, onEnd }: ResultListProps) {
  const current = useRef<HTMLLIElement>(null);
  useEffect(() => void current.current?.scrollIntoView({ block: "nearest" }), [position, entries]);

  const onScroll = ({ currentTarget }: UIEvent<HTMLElement>) => {
    const { scrollHeight, scrollTop, clientHeight } = currentTarget;
    if (scrollHeight - scrollTop - clientHeight < NEAR) onEnd();
  };

  return (
    <ul
      id={id}
      className="lb-results"
      role="listbox"
      aria-label="Results"
      onScroll={onScroll}
      onMouseDown={(event) => event.preventDefault()}
    >
      {entries.map(({ name, description, pins }, index) => (
        <li
          key={name}
          ref={index === position ? current : null}
          id={optionId(id, index)}
          role="option"
          aria-selected={index === position}
          onClick={() => onMove(index)}
          onDoubleClick={onTake}
        >
          <span>
            <strong>{name}</strong>
            {isOwn(name) && <span className="lb-own">Own part</span>}
          </span>
          <span className="lb-pins">{countsInWords([[pins, kind === "symbol" ? "pin" : "pad"]])}</span>
          <span className="lb-description">{description}</span>
        </li>
      ))}
    </ul>
  );
}
