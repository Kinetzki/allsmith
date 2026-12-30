import type { ReactNode } from "react";

import type { ExportItem } from "../../shared/contract";
import { commonTo } from "../../shared/model/commonTo";
import { Button, Checkbox, Dialog, ErrorNote } from "../../shared/ui";
import { chooseForExport } from "../exportChoice";
import { closeQuestion } from "../shell";
import { useTicks } from "./useTicks";

/** What parts and boards have in common here. */
interface Exportable {
  id: string;
  left_out_of_export?: boolean;
}

/** For the tick of a line. */
export interface Tick {
  value: boolean;
  disabled: boolean;
  onChange(next: boolean): void;
}

interface ExportListProps<T extends Exportable> {
  title: string;
  type: ExportItem["type"];
  /** All that the project has, also those that cannot be exported. */
  items: T[];
  canExport?(item: T): boolean;
  /** What is written for each of them, such as "file". */
  each: string;
  line(item: T, tick: Tick): ReactNode;
  /** Goes on with the ticked ones, once the project has kept the choice. */
  onExport(ids: string[]): Promise<void>;
}

/** An agent can go on working while the list is open, so the list follows the project. */
export function ExportListDialog<T extends Exportable>(props: ExportListProps<T>) {
  const { title, type, items, canExport = () => true, each, line, onExport } = props;
  const { ticks, tick, goOn, busy, failure } = useTicks();

  const offered = items.filter(canExport);
  const isTicked = (item: T) => ticks.get(item.id) ?? isTickedInProject(item);
  const ticked = offered.filter(isTicked);
  const change = (of: T[], next: boolean) => tick(of.map((item) => [item.id, isTickedInProject(item)]), next);
  const goAhead = () =>
    goOn(
      (choice) => chooseForExport(type, choice),
      () => {
        closeQuestion();
        void onExport(ticked.map(({ id }) => id));
      },
    );

  return (
    <Dialog
      title={title}
      width="medium"
      onCancel={closeQuestion}
      actions={
        <>
          <Button onClick={closeQuestion}>Cancel</Button>
          <Button variant="primary" data-autofocus disabled={busy || ticked.length === 0} onClick={goAhead}>
            Export…
          </Button>
        </>
      }
    >
      <p>The project remembers your choice.</p>
      <ul className="ap-ticks">
        <li className="ap-ticks-all">
          <Checkbox
            label={`All ${type}s`}
            value={ticked.length > 0 && commonTo(offered.map(isTicked))}
            disabled={busy || offered.length === 0}
            onChange={(next) => change(offered, next)}
          />
        </li>
        {items.map((item) => (
          <li key={item.id}>
            {line(item, {
              value: ticked.includes(item),
              disabled: busy || !offered.includes(item),
              onChange: (next) => change([item], next),
            })}
          </li>
        ))}
      </ul>
      <p aria-live="polite">
        {ticked.length > 0 ? `${ticked.length} of ${items.length} ${type}s, one ${each} each.` : `No ${type} is ticked.`}
      </p>
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
    </Dialog>
  );
}

const isTickedInProject = ({ left_out_of_export }: Exportable): boolean => !left_out_of_export;
