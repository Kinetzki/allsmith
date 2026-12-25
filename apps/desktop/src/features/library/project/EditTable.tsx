import { type ReactNode, useEffect, useRef, useState } from "react";

import { compareNames } from "../../../shared/flat/listing";
import { useFirstOnes } from "../../../shared/flat/useFirstOnes";
import type { Row } from "./rows";

interface EditTableProps<T> {
  title: string;
  columns: string[];
  rows: T[];
  /** The key of the row that is worked on. */
  active: string | undefined;
  /** The row to go to. A new object each time. */
  sought: { key: string } | undefined;
  onActive(row: T): void;
  /** The cells of a row. */
  children(row: T): ReactNode;
}

/** Pins or pads, each cell a field of its own. */
export function EditTable<T extends Row>({ title, columns, rows, active, sought, onActive, children }: EditTableProps<T>) {
  const { shown, rest, showAll } = useFirstOnes(useSteadyOrder(rows), title.toLowerCase());
  const body = useRef<HTMLTableSectionElement>(null);

  useEffect(() => {
    if (!sought) return;
    const row = [...(body.current?.rows ?? [])].find(({ dataset }) => dataset["key"] === sought.key);
    if (row) row.querySelector("input")?.focus();
    else showAll();
  }, [sought, shown.length]);

  return (
    <div className="lb-table lb-edit">
      <table className="ui-table" aria-label={title}>
        <thead>
          <tr>
            {columns.map((column) => (
              <th key={column}>{column}</th>
            ))}
          </tr>
        </thead>
        <tbody ref={body}>
          {shown.map((row) => (
            <tr key={row.key} data-key={row.key} aria-current={row.key === active} onFocus={() => onActive(row)}>
              {children(row)}
            </tr>
          ))}
        </tbody>
      </table>
      {rest}
    </div>
  );
}

/** By number as the table opens. After that a row keeps its place, or it would jump away while one works on it. */
function useSteadyOrder<T extends Row>(rows: T[]): T[] {
  const [places] = useState(
    () => new Map(rows.toSorted((a, b) => compareNames(a.number, b.number)).map(({ key }, place) => [key, place])),
  );
  const placeOf = ({ key }: Row) => places.get(key) ?? places.size;
  return rows.toSorted((a, b) => placeOf(a) - placeOf(b));
}
