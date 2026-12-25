import { useState } from "react";

import type { Size } from "../../../shared/contract";
import { Icon } from "../../../shared/icons/Icon";
import { Menu, type MenuEntry } from "../../../shared/ui";
import { change } from "../changes";
import type { OpenPage } from "../model/open";
import { componentsOn } from "./componentsOn";
import { DeletePageDialog } from "./DeletePageDialog";
import { PageSizeDialog } from "./PageSizeDialog";
import { isSameSize, isWide, PAPERS, paperOf, sizeInWords, turned } from "./papers";

const SEPARATOR: MenuEntry = { type: "separator" };

/** Shows how large the open page is, and offers what can be done with it. */
export function PageMenu({ open, onRename }: { open: OpenPage; onRename(): void }) {
  const { project, circuit, page } = open;
  const { size } = page;
  const [question, setQuestion] = useState<"size" | "delete">();
  const close = () => setQuestion(undefined);

  const lay = (next: Size) => {
    if (isSameSize(next, size)) return;
    void change(circuit.id, [{ type: "change_page", page: page.id, size: next }], "Change page size");
  };
  const remove = () => void change(circuit.id, [{ type: "delete_page", page: page.id }], "Delete page");

  const paper = paperOf(size);
  const [isUpright, isLying] = [size[0] < size[1], isWide(size)];
  const entries: MenuEntry[] = [
    ...PAPERS.map((one): MenuEntry => ({
      type: "item",
      label: one.name,
      checked: one === paper,
      run: () => lay(isUpright ? one.size : turned(one.size)),
    })),
    { type: "item", label: "Own size…", checked: !paper, run: () => setQuestion("size") },
    SEPARATOR,
    { type: "item", label: "Upright", checked: isUpright, run: () => lay(isUpright ? size : turned(size)) },
    { type: "item", label: "Wide", checked: isLying, run: () => lay(isLying ? size : turned(size)) },
    SEPARATOR,
    { type: "item", label: "Rename", run: onRename },
    {
      type: "item",
      label: "Delete page",
      disabled: circuit.pages.length === 1,
      run: () => (componentsOn(circuit, page).length > 0 ? setQuestion("delete") : remove()),
    },
  ];
  const words = sizeInWords(size, project.units);
  return (
    <>
      <Menu
        accessibleName={`${page.name}: ${words}`}
        label={
          <>
            {words}
            <Icon name="chevron_down" size={12} />
          </>
        }
        entries={entries}
        align="end"
        opens="up"
      />
      {question === "size" && <PageSizeDialog open={open} onClose={close} />}
      {question === "delete" && (
        <DeletePageDialog
          circuit={circuit}
          page={page}
          onCancel={close}
          onDelete={() => {
            close();
            remove();
          }}
        />
      )}
    </>
  );
}
