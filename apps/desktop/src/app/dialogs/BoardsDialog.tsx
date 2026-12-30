import { useState } from "react";

import type { Board, BoardId, JlcpcbKind } from "../../shared/contract";
import { useProblemCounts } from "../../shared/state/problemCounts";
import { useSession } from "../../shared/state/session";
import { Button, Checkbox } from "../../shared/ui";
import { countsInWords } from "../../shared/units/count";
import { exportBoards } from "../boardFiles";
import { useKindsForJlcpcb } from "../partsForJlcpcb";
import type { Question } from "../shell";
import { ExportListDialog, type Tick } from "./ExportListDialog";
import { JlcpcbPartsDialog } from "./JlcpcbPartsDialog";

interface Opened {
  board: BoardId;
  kinds: JlcpcbKind[];
}

/** For JLCPCB it also says how many parts are soldered, and leads to the list of them (D127, D128). */
export function BoardsDialog({ question: { format } }: { question: Extract<Question, { type: "boards_to_export" }> }) {
  const boards = useSession((state) => state.snapshot?.project.boards) ?? [];
  const [opened, setOpened] = useState<Opened>();
  const openedName = boards.find(({ id }) => id === opened?.board)?.name ?? "this board";
  const isForJlcpcb = format === "jlcpcb";
  return (
    <>
      <ExportListDialog
        title={isForJlcpcb ? "Which boards do you want to export for JLCPCB?" : "Which boards do you want as factory files?"}
        type="board"
        items={boards}
        written={isForJlcpcb ? "one folder each" : "one zip file each"}
        line={(board, tick) =>
          isForJlcpcb ? (
            <LineWithParts board={board} tick={tick} onOpen={(kinds) => setOpened({ board: board.id, kinds })} />
          ) : (
            <Checkbox label={<Name board={board} />} {...tick} />
          )
        }
        onExport={(ids) => exportBoards(ids, format)}
      />
      {opened && (
        <JlcpcbPartsDialog
          board={opened.board}
          kinds={opened.kinds}
          title={`Which parts of ${openedName} should JLCPCB solder?`}
          action="OK"
          onClose={() => setOpened(undefined)}
        />
      )}
    </>
  );
}

/** Also says how many errors stand against making it, with those of its circuit. */
function Name({ board: { id, name, circuit } }: { board: Board }) {
  const onBoard = useProblemCounts(id)?.errors ?? 0;
  const inCircuit = useProblemCounts(circuit ?? "")?.errors ?? 0;
  const errors = countsInWords([[onBoard + inCircuit, "error"]]);
  return (
    <>
      <span>{name}</span> {errors && <span className="ap-remark ap-remark-error">{errors}</span>}
    </>
  );
}

interface LineWithPartsProps {
  board: Board;
  tick: Tick;
  onOpen(kinds: JlcpcbKind[]): void;
}

function LineWithParts({ board, tick, onOpen }: LineWithPartsProps) {
  const reply = useKindsForJlcpcb(board.id);
  const kinds = reply?.value;
  const label = (
    <>
      <Name board={board} />{" "}
      <span className="ap-remark ap-ticks-below">{reply?.failure?.message ?? (kinds && solderedOf(kinds))}</span>
    </>
  );
  return (
    <>
      <Checkbox label={label} {...tick} />
      {kinds && kinds.length > 0 && (
        <Button
          aria-label={`Parts of ${board.name}…`}
          disabled={tick.disabled}
          tabIndex={tick.tabIndex}
          onClick={() => onOpen(kinds)}
        >
          Parts…
        </Button>
      )}
    </>
  );
}

function solderedOf(kinds: JlcpcbKind[]): string {
  const parts = kinds.flatMap((kind) => kind.parts);
  if (parts.length === 0) return "No parts for JLCPCB to solder";
  return `JLCPCB solders ${parts.filter((part) => part.is_soldered).length} of ${parts.length} parts`;
}
