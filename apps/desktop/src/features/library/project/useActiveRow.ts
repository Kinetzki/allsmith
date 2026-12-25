import { useState } from "react";

import type { Row } from "./rows";

/** The row that is worked on, which the picture marks. A click in the picture leads to a row, too. */
export function useActiveRow<T extends Row>(rows: T[], onActive?: (row: T) => void) {
  const [active, setActive] = useState<string>();
  const [sought, setSought] = useState<{ key: string }>();
  return {
    marked: rows.find(({ key }) => key === active)?.item,
    onPick: (item: string) => {
      const row = rows.find((one) => one.item === item);
      if (row) setSought({ key: row.key });
    },
    table: {
      rows,
      active,
      sought,
      onActive: (row: T) => {
        setActive(row.key);
        setSought(undefined);
        onActive?.(row);
      },
    },
  };
}
