import { useEffect, useRef } from "react";

import type { Circuit, Page, PageId } from "../../../shared/contract";
import { RenameInput } from "../../../shared/ui";
import { change } from "../changes";
import { openPage } from "./openPage";

interface PageTabsProps {
  circuit: Circuit;
  open: Page;
  renamed: PageId | undefined;
  /** Nothing when it is over. */
  onRename(page: PageId | undefined): void;
}

/** A click opens a page, a double click or F2 renames it. */
export function PageTabs({ circuit, open, renamed, onRename }: PageTabsProps) {
  const current = useRef<HTMLButtonElement>(null);
  // A page can also be opened from the list of components, while its tab is out of sight.
  useEffect(() => void current.current?.scrollIntoView({ block: "nearest", inline: "nearest" }), [open.id]);

  const finish = (page: PageId, name: string | null) => {
    onRename(undefined);
    if (name) void change(circuit.id, [{ type: "change_page", page, name }], "Rename page");
  };
  return (
    <nav className="ci-tabs" aria-label="Pages">
      {circuit.pages.map(({ id, name }) =>
        id === renamed ? (
          <RenameInput key={id} name={name} onDone={(next) => finish(id, next)} />
        ) : (
          <button
            key={id}
            ref={id === open.id ? current : null}
            type="button"
            title={name}
            aria-current={id === open.id && "page"}
            onClick={() => openPage(circuit.id, id)}
            onDoubleClick={() => onRename(id)}
            onKeyDown={({ key }) => key === "F2" && onRename(id)}
          >
            {name}
          </button>
        ),
      )}
    </nav>
  );
}
