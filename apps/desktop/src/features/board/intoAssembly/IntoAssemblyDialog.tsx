import { useState } from "react";

import type { Board, Command, Project } from "../../../shared/contract";
import { freeName } from "../../../shared/model/freeName";
import { newId } from "../../../shared/model/ids";
import { newInstance } from "../../../shared/model/members";
import { apply } from "../../../shared/state/session";
import { openDocument, workspace } from "../../../shared/state/workspace";
import { Button, Checkbox, Dialog, ErrorNote, Select, useAction } from "../../../shared/ui";

/** In place of the id of an assembly. */
const NEW = "new";

/** Asks which assembly the board goes into, and opens that one. */
export function IntoAssemblyDialog({ project, board, onClose }: { project: Project; board: Board; onClose(): void }) {
  const { assemblies } = project;
  const [latest] = useState(() => workspace.get().latest.assembly?.id);
  const offered = [...assemblies].sort((a, b) => Number(b.id === latest) - Number(a.id === latest));
  const [chosen, choose] = useState(offered[0]?.id ?? NEW);
  const [isGrounded, setGrounded] = useState<boolean>();
  const { busy, failure, run } = useAction();

  const target = assemblies.find(({ id }) => id === chosen);
  const instances = target?.instances ?? [];
  // The first one stays in place, so that others can join it.
  const grounded = isGrounded ?? instances.length === 0;
  const isInThere = instances.some((instance) => "board" in instance && instance.board === board.id);

  const put = () =>
    run(async () => {
      const id = target?.id ?? newId();
      const made: Command[] = target ? [] : [{ type: "add_assembly", id, name: freeName("Assembly", assemblies) }];
      const instance = newInstance({ board: board.id }, grounded);
      await apply([...made, { type: "add_instance", assembly: id, instance }], "Put board into assembly");
      onClose();
      openDocument({ type: "assembly", id });
    });

  return (
    <Dialog
      title={`Put ${board.name} into an assembly`}
      onCancel={onClose}
      actions={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button
            variant="primary"
            data-autofocus
            disabled={busy || !(target || chosen === NEW)}
            onClick={() => void put()}
          >
            Insert
          </Button>
        </>
      }
    >
      <Select
        label="Assembly"
        value={chosen}
        options={[...offered.map(({ id, name }) => ({ value: id, label: name })), { value: NEW, label: "New assembly" }]}
        onChange={choose}
      />
      <Checkbox label="Fixed in place" value={grounded} onChange={setGrounded} />
      {isInThere && <p role="status">This board is in there already. Another one is added.</p>}
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
    </Dialog>
  );
}
