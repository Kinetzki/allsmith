import type { Assembly, BoardId, Project } from "../../../shared/contract";
import { sentence } from "../../../shared/ipc/failure";
import { componentIn, nameOnBoard } from "../../../shared/model/boardComponents";
import { clearSelection, type PickedComponent } from "../../../shared/state/selection";
import { Button, Facts, IconButton, Section } from "../../../shared/ui";
import { useBoxOf } from "./boxedComponents";
import { HeightField } from "./HeightField";

export type ShowOnBoard = (board: BoardId, item: string) => void;

interface ComponentInfoProps {
  project: Project;
  assembly: Assembly;
  picked: PickedComponent;
  onShowOnBoard: ShowOnBoard;
}

/** What the user has clicked on a board that stands in an assembly. */
export function ComponentInfo({ project, assembly, picked, onShowOnBoard }: ComponentInfoProps) {
  const box = useBoxOf(picked);
  const found = componentIn(project, assembly, picked);
  if (!found) return null;
  const { board, component } = found;
  const { reference, value, footprint } = component;
  return (
    <Section
      title={nameOnBoard(component)}
      actions={<IconButton icon="close" label="Clear the selection" onClick={clearSelection} />}
    >
      <Facts
        facts={[
          ["Reference", reference || "None"],
          ["Value", value || "None"],
          ["Footprint", footprint?.name ?? "Deleted"],
          ["Board", board.name],
        ]}
      />
      <div className="pn-form">
        {box && <p className="pn-remark">A box stands in for it. {sentence(box.reason)}</p>}
        {box && footprint && <HeightField key={footprint.id} project={project} footprint={footprint} />}
        <div className="pn-buttons">
          <Button icon="board" onClick={() => onShowOnBoard(board.id, picked.item)}>
            Show on the board
          </Button>
        </div>
      </div>
    </Section>
  );
}
