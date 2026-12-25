import { openProblems } from "../../features/panels";
import type { BoardId, CheckedItem } from "../../shared/contract";
import { sentence } from "../../shared/ipc/failure";
import { problemCountsOf } from "../../shared/state/problemCounts";
import { session } from "../../shared/state/session";
import { Button, Dialog } from "../../shared/ui";
import { countsInWords } from "../../shared/units/count";
import { exportFactoryFiles } from "../exchange";
import { closeQuestion, type Question } from "../shell";

export function BoardProblemsDialog({ question }: { question: Extract<Question, { type: "board_problems" }> }) {
  const { board, total, problems } = question;
  const more = total - problems.length;

  const showProblems = () => {
    closeQuestion();
    openProblems(whereErrorsAre(board));
  };
  const exportAnyway = () => {
    closeQuestion();
    void exportFactoryFiles(board, true);
  };

  return (
    <Dialog
      title={`This board has ${countsInWords([[total, "error"]])}`}
      onCancel={closeQuestion}
      actions={
        <>
          <Button variant="danger" onClick={exportAnyway}>
            Export anyway
          </Button>
          <Button onClick={closeQuestion}>Cancel</Button>
          <Button variant="primary" data-autofocus onClick={showProblems}>
            Show problems
          </Button>
        </>
      }
    >
      <p>Boards made from these files may not work.</p>
      <ul className="ap-errors">
        {problems.map(({ title, text }, index) => (
          <li key={index}>
            <h3>{title}</h3>
            <p>{sentence(text)}</p>
          </li>
        ))}
      </ul>
      {more > 0 && <p>and {more} more</p>}
    </Dialog>
  );
}

/** The errors of the circuit count, too. Its list is shown only when the board itself has none. */
function whereErrorsAre(id: BoardId): CheckedItem {
  const circuit = session.get().snapshot?.project.boards.find((board) => board.id === id)?.circuit;
  const isBoardFine = problemCountsOf(id)?.errors === 0;
  return circuit && isBoardFine ? { type: "circuit", id: circuit } : { type: "board", id };
}
