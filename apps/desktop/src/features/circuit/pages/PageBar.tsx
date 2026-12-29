import { Fragment, useState } from "react";

import type { PageId } from "../../../shared/contract";
import { IconButton, LockedWhen } from "../../../shared/ui";
import type { OpenPage } from "../model/open";
import { addPage } from "./addPage";
import { DeletePage } from "./DeletePage";
import { PageMenu } from "./PageMenu";
import { PageTabs } from "./PageTabs";

/** Below the page: the way to the others, and what can be done with this one. */
export function PageBar({ open, isLocked }: { open: OpenPage; isLocked: boolean }) {
  const { circuit, page } = open;
  const [renamed, setRenamed] = useState<PageId>();
  const [isAdding, setAdding] = useState(false);
  const add = async () => {
    setAdding(true);
    await addPage(circuit);
    setAdding(false);
  };
  return (
    <div className="ci-pages">
      <PageTabs circuit={circuit} open={page} renamed={renamed} onRename={(id) => !isLocked && setRenamed(id)} />
      <LockedWhen isLocked={isLocked}>
        <IconButton icon="insert" label="New page" disabled={isAdding} onClick={() => void add()} />
        <Fragment key={page.id}>
          <PageMenu open={open} onRename={() => setRenamed(page.id)} />
          <DeletePage circuit={circuit} page={page} />
        </Fragment>
      </LockedWhen>
    </div>
  );
}
