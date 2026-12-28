import type { Project } from "../../../shared/contract";
import type { IconName } from "../../../shared/icons/paths";
import type { Task } from "../../../shared/state/workspace";

interface Insertion {
  icon: IconName;
  label: string;
  task: Task;
  /** Why it cannot be done. */
  missing: string | false;
}

/** What can be put into an assembly. */
export const insertions = ({ parts, boards }: Project): Insertion[] => [
  {
    icon: "insert",
    label: "Insert part",
    task: { type: "insert_part" },
    missing: parts.length === 0 && "The project has no parts",
  },
  {
    icon: "board",
    label: "Insert board",
    task: { type: "insert_board" },
    missing: boards.length === 0 && "The project has no boards",
  },
];
