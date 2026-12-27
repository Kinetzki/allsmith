import { useMemo } from "react";

import type { Command, Project } from "../../../shared/contract";
import type { ProjectItem } from "../../../shared/model/projectItems";
import { usedParts, usersOf } from "../../../shared/model/usage";
import { session } from "../../../shared/state/session";
import { createStore, useStore } from "../../../shared/state/store";
import { IconButton, Section } from "../../../shared/ui";
import { namesInWords } from "../../../shared/units/count";
import { ItemList } from "./ItemList";
import { KINDS } from "./kinds";

const CLOSED = { symbol: false, footprint: false, simulation_model: false };

/** Outlives the tree, which is made anew with each document that is opened. */
const store = createStore(CLOSED);

let folder = session.get().project?.folder;
session.subscribe(() => {
  const { project } = session.get();
  if (project?.folder === folder) return;
  folder = project?.folder;
  store.set(CLOSED);
});

interface PartCopiesProps {
  project: Project;
  type: keyof typeof CLOSED;
  change(command: Command): void;
}

/** What components bring along. Few people look at it, so it is out of the way at first. */
export function PartCopies({ project, type, change }: PartCopiesProps) {
  const isOpen = useStore(store, (state) => state[type]);
  const used = useMemo(() => usedParts(project), [project]);
  const mark = ({ id }: ProjectItem) => !used.has(id) && <span className="pn-unused">unused</span>;
  // The others tell it when they are opened.
  const users = (item: ProjectItem) => used.has(item.id) && `Used by ${namesInWords(usersOf(project, item).names)}`;
  if (project[`${type}s`].length === 0) return null;
  const { title } = KINDS[type];
  return (
    <Section
      title={title}
      actions={
        <IconButton
          icon={isOpen ? "chevron_down" : "chevron_right"}
          label={`${isOpen ? "Hide" : "Show"} ${title.toLowerCase()}`}
          aria-expanded={isOpen}
          onClick={() => store.set({ [type]: !isOpen })}
        />
      }
    >
      {isOpen && (
        <ItemList {...{ project, type, change, mark }} {...(type === "simulation_model" && { note: users })} />
      )}
    </Section>
  );
}
