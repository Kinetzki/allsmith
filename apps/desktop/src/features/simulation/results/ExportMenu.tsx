import { createPortal } from "react-dom";

import type { JobId, Recorded } from "../../../shared/contract";
import { Icon } from "../../../shared/icons/Icon";
import { Menu, type MenuEntry } from "../../../shared/ui";
import type { Seen } from "../curves/Curves";
import type { Range } from "../curves/range";

/** Writes every point of these curves into a file, or of all that were recorded when `of` is empty. */
export type ExportCurves = (job: JobId, of: Recorded[], part: Range | null) => void;

interface ExportMenuProps extends Seen {
  /** Where it stands. What it offers is only known beside the curves. */
  place: Element;
  onExport: ExportCurves;
}

export function ExportMenu({ place, job, of, part, onExport }: ExportMenuProps) {
  const entry = (label: string, of: Recorded[], range: Range | null): MenuEntry => ({
    type: "item",
    label,
    run: () => onExport(job, of, range),
  });
  const entries = [entry("Everything that was recorded…", [], null)];
  if (of.length > 0 && part) entries.unshift(entry(`These curves from ${part.from} to ${part.to}…`, of, part.range));
  if (of.length > 0) entries.unshift(entry("These curves…", of, null));
  return createPortal(
    <Menu
      accessibleName="Export as CSV"
      label={
        <>
          <Icon name="export" size={14} />
          Export as CSV
          <Icon name="chevron_down" size={12} />
        </>
      }
      entries={entries}
      align="end"
      opens="up"
    />,
    place,
  );
}
