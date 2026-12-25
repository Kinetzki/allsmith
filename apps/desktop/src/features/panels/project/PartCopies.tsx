import { useMemo } from "react";

import type { Command, Project } from "../../../shared/contract";
import type { ProjectItem } from "../../../shared/model/projectItems";
import { usedParts } from "../../../shared/model/usage";
import { session } from "../../../shared/state/session";
import { createStore, useStore } from "../../../shared/state/store";
import { IconButton, Section } from "../../../shared/ui";
import { ItemList } from "./ItemList";
import { KINDS } from "./kinds";

/** Outlives the tree, which is made anew with each document that is opened. */
const store = createStore({ isOpen: false });

let folder = session.get().project?.folder;
session.subscribe(() => {
  const { project } = session.get();
  if (project?.folder === folder) return;
  folder = project?.folder;
  store.set({ isOpen: false });
});

/** Symbols and footprints come along with components. Few people look at them, so they are out of the way at first. */
export function PartCopies({ project, change }: { project: Project; change(command: Command): void }) {
  const isOpen = useStore(store, (state) => state.isOpen);
  const used = useMemo(() => usedParts(project), [project]);
  const mark = ({ id }: ProjectItem) => !used.has(id) && <span className="pn-unused">unused</span>;
  const types = (["symbol", "footprint"] as const).filter((type) => project[`${type}s`].length > 0);
  if (types.length === 0) return null;
  return (
    <Section
      title="Symbols and footprints"
      actions={
        <IconButton
          icon={isOpen ? "chevron_down" : "chevron_right"}
          label={isOpen ? "Hide symbols and footprints" : "Show symbols and footprints"}
          aria-expanded={isOpen}
          onClick={() => store.set({ isOpen: !isOpen })}
        />
      }
    >
      {isOpen &&
        types.map((type) => (
          <section key={type} aria-label={KINDS[type].title}>
            <h3 className="pn-group">{KINDS[type].title}</h3>
            <ItemList {...{ project, type, change, mark }} />
          </section>
        ))}
    </Section>
  );
}
