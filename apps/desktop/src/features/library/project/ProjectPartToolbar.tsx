import type { Command, LibraryItem, Project, ProjectPart } from "../../../shared/contract";
import { AddToLibrary } from "../../../shared/flat/AddToLibrary";
import { toFailure } from "../../../shared/ipc/failure";
import { usersOf } from "../../../shared/model/usage";
import { apply } from "../../../shared/state/session";
import { ToolButton, useAction } from "../../../shared/ui";
import { namesInWords } from "../../../shared/units/count";
import type { OnFailure } from "./corrections";

interface ProjectPartToolbarProps {
  project: Project;
  item: LibraryItem;
  onFailure: OnFailure;
}

export function ProjectPartToolbar({ project, item, onFailure }: ProjectPartToolbarProps) {
  const { type } = item;
  const { id } = item.type === "symbol" ? item.symbol : item.footprint;
  const part: ProjectPart = type === "symbol" ? { type, symbol: id } : { type, footprint: id };
  const removal: Command = type === "symbol" ? { type: "delete_symbol", symbol: id } : { type: "delete_footprint", footprint: id };
  const { names } = usersOf(project, { type, id });
  const { busy, run } = useAction();
  const remove = () => run(() => apply([removal]).catch((cause: unknown) => onFailure(toFailure(cause))));
  return (
    <div className="ui-toolbar" role="toolbar" aria-label={type === "symbol" ? "Symbol" : "Footprint"}>
      <AddToLibrary
        part={part}
        button={(props) => <ToolButton icon="library" label="Add to own library" {...props} />}
        onFailure={onFailure}
      />
      <ToolButton
        icon="delete"
        label="Delete"
        title={names.length > 0 ? `Still used by ${namesInWords(names)}` : "Delete from the project"}
        disabled={busy || names.length > 0}
        onClick={() => void remove()}
      />
    </div>
  );
}
