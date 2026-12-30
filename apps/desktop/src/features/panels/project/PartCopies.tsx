import { useMemo } from "react";

import type { Command, Project } from "../../../shared/contract";
import type { ProjectItem } from "../../../shared/model/projectItems";
import { usedParts, usersOf } from "../../../shared/model/usage";
import { namesInWords } from "../../../shared/units/count";
import { Folding } from "./Folding";
import { ItemList } from "./ItemList";
import { KINDS } from "./kinds";

interface PartCopiesProps {
  project: Project;
  type: "symbol" | "footprint" | "simulation_model";
  change(command: Command): void;
}

/** What components bring along. Few people look at it, so it is out of the way at first. */
export function PartCopies({ project, type, change }: PartCopiesProps) {
  const used = useMemo(() => usedParts(project), [project]);
  const mark = ({ id }: ProjectItem) => !used.has(id) && <span className="pn-unused">unused</span>;
  // The others tell it when they are opened.
  const users = (item: ProjectItem) => used.has(item.id) && `Used by ${namesInWords(usersOf(project, item).names)}`;
  if (project[`${type}s`].length === 0) return null;
  return (
    <Folding type={type} title={KINDS[type].title}>
      <ItemList {...{ project, type, change, mark }} {...(type === "simulation_model" && { note: users })} />
    </Folding>
  );
}
