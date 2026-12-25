import type { SceneRequest } from "../contract";
import { useNets } from "../state/useNets";
import { ErrorNote } from "../ui";
import { useFirstOnes } from "./useFirstOnes";

/** A pin or pad. */
export interface NetRow {
  /** As the picture calls it. */
  item: string;
  number: string;
  name?: string;
  /** Said in place of its net. */
  note?: string | undefined;
}

interface NetTableProps {
  /** What the rows are, such as `Pins`. */
  title: string;
  request: SceneRequest;
  rows: NetRow[];
}

/** What the pins or pads of a component are connected to. */
export function NetTable({ title, request, rows }: NetTableProps) {
  const { shown, rest } = useFirstOnes(rows, title.toLowerCase());
  const nets = useNets(request, shown.map(({ item }) => item));
  if (rows.length === 0) return null;
  const hasNames = rows.some(({ name }) => name !== undefined);
  return (
    <>
      <h4>{title}</h4>
      {nets?.failure && <ErrorNote>The nets could not be read. {nets.failure.message}</ErrorNote>}
      <table className="ui-table fl-nets" aria-label={title}>
        <thead>
          <tr>
            <th>Number</th>
            {hasNames && <th>Name</th>}
            <th>Net</th>
          </tr>
        </thead>
        <tbody>
          {shown.map(({ item, number, name, note }, index) => (
            <tr key={item}>
              <td>{number}</td>
              {hasNames && <td>{name}</td>}
              <td>{note ?? (nets?.value ? (nets.value[index] ?? "None") : "")}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {rest}
    </>
  );
}
